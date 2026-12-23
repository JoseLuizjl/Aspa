use super::{Entry, Kind};
use anyhow::{Result, ensure};
use crossbeam_channel::{Sender, bounded};
use rusqlite::{Connection, ErrorCode, OptionalExtension, params};
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub(super) const FILES: [&str; 2] = ["translations-v1.sqlite3", "voices-v1.sqlite3"];
const MIB: i64 = 1024 * 1024;

struct Table(Connection);

impl Table {
    fn open(path: &Path, limit: i64) -> Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_millis(30))?;
        db.execute_batch(
            "PRAGMA trusted_schema=OFF;
            PRAGMA journal_mode=DELETE;
            PRAGMA secure_delete=ON;
            PRAGMA cache_size=-512;
            PRAGMA synchronous=NORMAL;",
        )?;
        let page_size: i64 = db.query_row("PRAGMA page_size", [], |r| r.get(0))?;
        let pages = limit / page_size;
        let actual: i64 =
            db.query_row(&format!("PRAGMA max_page_count={pages}"), [], |r| r.get(0))?;
        ensure!(actual == pages, "Memory file exceeds its budget");
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS entries (
            id INTEGER PRIMARY KEY, key TEXT UNIQUE NOT NULL, data BLOB NOT NULL,
            priority INTEGER NOT NULL, bonus INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS eviction ON entries(priority, id);",
        )?;
        Ok(Self(db))
    }

    fn read(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let mut stmt = self.0.prepare_cached(
            "SELECT data FROM entries WHERE key=?1 AND length(data) BETWEEN 1 AND 1000000",
        )?;
        Ok(stmt.query_row([key], |row| row.get(0)).optional()?)
    }

    fn touch(&self, key: &str) -> Result<()> {
        // Repeats buy extra retention, capped so old favorites eventually lose to recent phrases.
        self.0
            .prepare_cached(
                "UPDATE entries SET priority =
            min(unixepoch()+604800, max(priority,unixepoch())+21600+bonus)
            WHERE key=?1",
            )?
            .execute([key])?;
        Ok(())
    }

    fn write(&self, key: &str, bytes: &[u8], cost_ms: u64) -> Result<()> {
        let bonus = cost_ms.min(3000) as i64 * 6;
        let mut insert = self.0.prepare_cached(
            "INSERT INTO entries(key,data,priority,bonus) VALUES(?1,?2,unixepoch()+?3,?3)
             ON CONFLICT(key) DO UPDATE SET data=excluded.data, bonus=excluded.bonus,
             priority=max(entries.priority,excluded.priority)",
        )?;
        for _ in 0..32 {
            match insert.execute(params![key, bytes, bonus]) {
                Ok(_) => return Ok(()),
                Err(e) if e.sqlite_error_code() == Some(ErrorCode::DiskFull) => {
                    // The page ceiling includes indexes and unused space, not just payload bytes.
                    let removed = self.0.execute(
                        "DELETE FROM entries WHERE id IN
                        (SELECT id FROM entries ORDER BY priority,id LIMIT 8)",
                        [],
                    )?;
                    ensure!(removed > 0, "No space for cache entry");
                }
                Err(e) => return Err(e.into()),
            }
        }
        anyhow::bail!("Cache entry too large")
    }
}

enum Request {
    Read(Kind, String, Sender<Option<Entry>>),
    Save(String, Entry, u64),
    Touch(Kind, String),
}

struct Worker {
    tx: Sender<Request>,
    handle: JoinHandle<()>,
}

pub(super) struct Disk {
    worker: Mutex<Option<Worker>>,
    failed: Arc<AtomicBool>,
}

impl Disk {
    pub(super) fn open(dir: &Path) -> Result<Self> {
        let tables = [
            Table::open(&dir.join(FILES[0]), 20 * MIB)?,
            Table::open(&dir.join(FILES[1]), 50 * MIB)?,
        ];
        let failed = Arc::new(AtomicBool::new(false));
        let error = failed.clone();
        let (tx, rx) = bounded(8);
        let handle = thread::Builder::new()
            .name("aspa-memory".into())
            .spawn(move || {
                for request in rx {
                    let result = match request {
                        Request::Read(kind, key, reply) => {
                            let table = &tables[kind as usize];
                            let data = table.read(&key);
                            let entry = data
                                .as_ref()
                                .ok()
                                .and_then(|v| v.as_deref())
                                .and_then(|v| Entry::decode(kind, v));
                            let hit = entry.is_some();
                            let _ = reply.send(entry);
                            data.and_then(|_| if hit { table.touch(&key) } else { Ok(()) })
                        }
                        Request::Save(key, value, cost) => {
                            tables[value.kind() as usize].write(&key, &value.encode(), cost)
                        }
                        Request::Touch(kind, key) => tables[kind as usize].touch(&key),
                    };
                    if result.is_err() {
                        error.store(true, Ordering::Release);
                    }
                }
            })?;
        Ok(Self {
            worker: Mutex::new(Some(Worker { tx, handle })),
            failed,
        })
    }

    pub(super) fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    fn queue(&self, request: Request) -> bool {
        self.worker
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|w| w.tx.try_send(request).is_ok())
    }

    pub(super) fn get(&self, kind: Kind, key: &str) -> Option<Entry> {
        let (reply, receive) = bounded(1);
        if !self.queue(Request::Read(kind, key.into(), reply)) {
            return None;
        }
        // A slow disk must not hold up the speech pipeline.
        receive
            .recv_timeout(Duration::from_millis(25))
            .ok()
            .flatten()
    }

    pub(super) fn save(&self, key: String, entry: Entry, cost_ms: u64) {
        self.queue(Request::Save(key, entry, cost_ms));
    }

    pub(super) fn touch(&self, kind: Kind, key: &str) {
        self.queue(Request::Touch(kind, key.into()));
    }

    pub(super) fn close(&self) {
        if let Some(worker) = self.worker.lock().unwrap().take() {
            drop(worker.tx);
            if worker.handle.join().is_err() {
                self.failed.store(true, Ordering::Release);
            }
        }
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eviction_keeps_frequent_items_and_bounds_database_pages() {
        let table = Table::open(Path::new(":memory:"), 128 * 1024).unwrap();
        let data = vec![7; 4096];
        table.write("favorite", &data, 120).unwrap();
        for _ in 0..10 {
            table.touch("favorite").unwrap();
        }
        for i in 0..100 {
            table.write(&i.to_string(), &data, 0).unwrap();
        }
        assert_eq!(table.read("favorite").unwrap(), Some(data));
        assert!(table.read("0").unwrap().is_none());
        assert!(table.read("99").unwrap().is_some());
        let bytes: i64 = table
            .0
            .query_row(
                "SELECT page_count*page_size FROM pragma_page_count, pragma_page_size",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(bytes <= 128 * 1024);
    }
}
