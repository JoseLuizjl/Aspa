//! Only outgoing translations and synthesized audio enter the optional disk store.
mod storage;

use crate::audio::Clip;
use anyhow::Result;
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use storage::{Disk, FILES};

#[derive(Clone, Copy)]
enum Kind {
    Translation,
    Speech,
}

#[derive(Clone)]
enum Entry {
    Text(String),
    Voice(Clip),
}

impl Entry {
    fn kind(&self) -> Kind {
        match self {
            Self::Text(_) => Kind::Translation,
            Self::Voice(_) => Kind::Speech,
        }
    }
    fn size(&self) -> usize {
        match self {
            Self::Text(text) => text.capacity(),
            Self::Voice(clip) => std::mem::size_of_val(&*clip.samples),
        }
    }
    fn encode(&self) -> Vec<u8> {
        match self {
            Self::Text(s) => s.as_bytes().to_vec(),
            Self::Voice(clip) => {
                let mut bytes = Vec::with_capacity(4 + clip.samples.len() * 2);
                bytes.extend(clip.rate.to_le_bytes());
                for sample in clip.samples.iter() {
                    bytes.extend(((sample.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes());
                }
                bytes
            }
        }
    }
    fn decode(kind: Kind, bytes: &[u8]) -> Option<Self> {
        match kind {
            Kind::Translation => {
                let text = std::str::from_utf8(bytes).ok()?;
                (!text.trim().is_empty() && text.encode_utf16().count() <= 5000)
                    .then(|| Self::Text(text.into()))
            }
            Kind::Speech => {
                if !(6..=960004).contains(&bytes.len()) || !bytes.len().is_multiple_of(2) {
                    return None;
                }
                let rate = u32::from_le_bytes(bytes[..4].try_into().ok()?);
                if !(8000..=48000).contains(&rate) {
                    return None;
                }
                let samples = bytes[4..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes(*b) as f32 / 32768.)
                    .collect();
                Some(Self::Voice(Clip { rate, samples }))
            }
        }
    }
}

struct Item {
    value: Entry,
    size: usize,
    hits: u16,
    used: u64,
    cost: u64,
    id: u64,
    next: u64,
    confidence: u8,
}

#[derive(Default)]
struct Hot {
    items: HashMap<String, Item>,
    bytes: usize,
    clock: u64,
    previous: Option<String>,
    predicted: Option<u64>,
}

impl Hot {
    fn observe(&mut self, key: &str) {
        self.clock += 1;
        if self.clock.is_multiple_of(128) {
            for item in self.items.values_mut() {
                item.hits /= 2;
                item.confidence /= 2;
            }
        }
        // Keep a single likely successor per phrase. It can only affect eviction.
        let id = self.items[key].id;
        if let Some(prev) = self.previous.as_ref().and_then(|p| self.items.get_mut(p)) {
            if prev.confidence == 0 {
                prev.next = id;
            }
            if prev.next == id {
                prev.confidence = prev.confidence.saturating_add(1).min(12);
            } else {
                prev.confidence -= 1;
            }
        }
        let item = self.items.get_mut(key).unwrap();
        item.used = self.clock;
        item.hits = item.hits.saturating_add(1);
        self.predicted = (item.confidence >= 2).then_some(item.next);
        self.previous = Some(key.into());
    }

    fn get(&mut self, key: &str) -> Option<Entry> {
        let value = self.items.get(key)?.value.clone();
        self.observe(key);
        Some(value)
    }

    fn insert(&mut self, key: String, value: Entry, cost_ms: u64) {
        let size = key.capacity() + value.size();
        if let Some(old) = self.items.remove(&key) {
            self.bytes -= old.size;
        }
        self.bytes += size;
        self.items.insert(
            key.clone(),
            Item {
                value,
                size,
                hits: 0,
                used: 0,
                cost: cost_ms.min(3000),
                id: self.clock + 1,
                next: 0,
                confidence: 0,
            },
        );
        self.observe(&key);
        while self.bytes > 16 * 1024 * 1024 || self.items.len() > 512 {
            let victim = self
                .items
                .iter()
                .min_by_key(|(_, i)| {
                    let benefit = u64::from(i.hits) * 8
                        + i.cost / 250
                        + u64::from(Some(i.id) == self.predicted) * 20;
                    (i.used + benefit / (1 + i.size as u64 / 262144), i.used)
                })
                .unwrap()
                .0
                .clone();
            self.bytes -= self.items.remove(&victim).unwrap().size;
        }
    }
}

#[derive(Default)]
pub struct Memory {
    hot: Mutex<Hot>,
    disk: Option<Disk>,
    hits: AtomicUsize,
}

impl Memory {
    pub fn open(dir: &Path) -> Result<Arc<Self>> {
        let mut create = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            create.mode(0o700);
        }
        create.recursive(true).create(dir)?;
        let disk = Disk::open(dir)?;
        Ok(Arc::new(Self {
            disk: Some(disk),
            ..Self::default()
        }))
    }
    pub fn clear_ram(&self) {
        *self.hot.lock().unwrap() = Hot::default();
        self.hits.store(0, Ordering::Relaxed);
    }
    pub fn close(&self) {
        if let Some(d) = &self.disk {
            d.close();
        }
    }
    pub fn erase(dir: &Path) -> Result<()> {
        for f in FILES {
            for suffix in ["", "-journal", "-wal", "-shm"] {
                match fs::remove_file(dir.join(format!("{f}{suffix}"))) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                    _ => {}
                }
            }
        }
        Ok(())
    }
    pub fn enabled(&self) -> bool {
        self.disk.is_some()
    }
    pub fn failed(&self) -> bool {
        self.disk.as_ref().is_some_and(Disk::failed)
    }
    pub fn hits(&self) -> usize {
        self.hits.load(Ordering::Relaxed)
    }
    fn get(&self, kind: Kind, key: &str) -> Option<Entry> {
        let cached = self.hot.lock().unwrap().get(key);
        let result = if let Some(value) = cached {
            if let Some(d) = &self.disk {
                d.touch(kind, key);
            }
            value
        } else {
            let value = self.disk.as_ref()?.get(kind, key)?;
            self.hot
                .lock()
                .unwrap()
                .insert(key.into(), value.clone(), 0);
            value
        };
        self.hits.fetch_add(1, Ordering::Relaxed);
        Some(result)
    }
    fn put(&self, key: String, value: Entry, cost_ms: u64) {
        self.hot
            .lock()
            .unwrap()
            .insert(key.clone(), value.clone(), cost_ms);
        if let Some(d) = &self.disk {
            d.save(key, value, cost_ms);
        }
    }
    pub(crate) fn translation(&self, key: &str) -> Option<String> {
        match self.get(Kind::Translation, key)? {
            Entry::Text(s) => Some(s),
            _ => None,
        }
    }
    pub(crate) fn remember_translation(&self, key: String, text: String, cost_ms: u64) {
        self.put(key, Entry::Text(text), cost_ms)
    }
    pub(crate) fn voice(&self, key: &str) -> Option<Clip> {
        match self.get(Kind::Speech, key)? {
            Entry::Voice(clip) => Some(clip),
            _ => None,
        }
    }
    pub(crate) fn remember_voice(&self, key: String, clip: Clip, cost_ms: u64) {
        if !clip.samples.is_empty() && clip.samples.len() <= 480000 {
            self.put(key, Entry::Voice(clip), cost_ms)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pipeline::Services, speech::Voice, stt::Stop};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn exact_reuse_survives_restart_without_network() {
        let dir = std::env::temp_dir().join(format!(
            "aspa-memory-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let original = Memory::open(&dir).unwrap();
        original.remember_translation("tr:0:1:Quero jogar".into(), "I want to play".into(), 120);
        original.remember_voice(
            "1Andrew:I want to play".into(),
            Clip {
                rate: 24000,
                samples: vec![0.25, -0.5].into(),
            },
            350,
        );
        original.close();
        assert!(!original.failed());
        let restored = Memory::open(&dir).unwrap();
        assert!(restored.translation("tr:0:1:Não quero jogar").is_none());
        assert!(restored.translation("tr:0:2:Quero jogar").is_none());
        assert!(restored.voice("1Brian:I want to play").is_none());
        assert!(restored.voice("0Andrew:I want to play").is_none());
        // A busy worker can miss the real-time deadline even when the row is durable.
        fn read_saved<T>(mut read: impl FnMut() -> Option<T>) -> T {
            let start = std::time::Instant::now();
            loop {
                if let Some(value) = read() {
                    return value;
                }
                assert!(
                    start.elapsed() < std::time::Duration::from_secs(2),
                    "Missing saved entry"
                );
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        assert_eq!(
            read_saved(|| restored.translation("tr:0:1:Quero jogar")),
            "I want to play"
        );
        let saved = read_saved(|| restored.voice("1Andrew:I want to play"));
        assert_eq!(saved.rate, 24000);
        let service = Services::with_memory(restored.clone()).unwrap();
        assert_eq!(
            service.translator.translate("Quero jogar", 0, 1).unwrap(),
            "I want to play"
        );
        let (voice, clip) = service
            .synth
            .get("I want to play", 1, Voice::Auto, &Stop::default())
            .unwrap();
        assert_eq!(voice, Voice::Andrew);
        assert_eq!(clip.rate, 24000);
        assert!((clip.samples[0] - 0.25).abs() < 0.0001);
        assert_eq!(restored.hits(), 4);
        restored.close();
        assert!(!restored.failed());
        Memory::erase(&dir).unwrap();
        restored.remember_translation("late".into(), "must not persist".into(), 0);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn repeated_pairs_predict_retention_but_never_supply_a_translation() {
        let mut hot = Hot::default();
        for word in ["a", "b", "c"] {
            hot.insert(word.into(), Entry::Text(word.into()), 0);
        }
        for _ in 0..4 {
            hot.get("a");
            hot.get("b");
        }
        hot.get("a");
        assert_eq!(hot.predicted, Some(hot.items["b"].id));
        assert!(hot.get("not a").is_none());
        for i in 0..510 {
            hot.insert(i.to_string(), Entry::Text("new".into()), 0);
        }
        assert!(hot.items.contains_key("b"));
        assert!(!hot.items.contains_key("c"));
        assert_eq!(hot.items.len(), 512);
        for i in 0..20 {
            hot.insert(
                format!("clip{i}"),
                Entry::Voice(Clip {
                    rate: 24000,
                    samples: vec![0.1; 350000].into(),
                }),
                20,
            );
            assert!(hot.bytes <= 16 * 1024 * 1024);
        }
    }

    #[test]
    fn invalid_cache_values_are_misses() {
        assert!(Entry::decode(Kind::Translation, &[0xff]).is_none());
        assert!(Entry::decode(Kind::Translation, b" ").is_none());
        assert!(Entry::decode(Kind::Speech, &[0; 8]).is_none());
        assert!(Entry::decode(Kind::Speech, &[1, 2, 3]).is_none());
    }
}
