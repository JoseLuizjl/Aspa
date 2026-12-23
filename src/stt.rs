use crate::{issue::Issue, language::LANG};
use anyhow::{Context, Result, ensure};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Default)]
pub struct Stop(Arc<AtomicBool>);
impl Stop {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    pub fn check(&self) -> Result<()> {
        ensure!(!self.stopped(), "Cancelled");
        Ok(())
    }
}
pub fn bin() -> Result<PathBuf> {
    Ok(std::env::current_exe()?
        .parent()
        .context("Missing executable directory")?
        .to_owned())
}
pub struct Worker(pub Child);
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub fn audio(args: &[&str]) -> Result<Worker> {
    let dir = bin()?.join("recognition");
    let mut command =
        Command::new(dir.join(format!("aspa-engine{}", std::env::consts::EXE_SUFFIX)));
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    Ok(Worker(
        command
            .current_dir(dir)
            .args(args)
            .env("OMP_WAIT_POLICY", "PASSIVE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context(Issue::Runtime)?,
    ))
}
fn clean(text: &str, len: usize) -> String {
    let mut lines = text.trim().lines();
    let first = lines.next().unwrap_or("").trim();
    let t = if first.chars().count() >= 10
        && lines
            .next()
            .is_some_and(|s| s.trim().to_lowercase() == first.to_lowercase())
        && lines.next().is_none()
    {
        first
    } else {
        text.trim()
    };
    if t == "[BLANK_AUDIO]"
        || t == "[Silence]"
        || t.encode_utf16().count() > (25 + len / 400).min(1000)
    {
        return String::new();
    }
    if let Some(s) = t.split_inclusive(['.', '?', '!', '…']).next()
        && s.len() >= 4
        && let Some(rest) = t[s.len()..].trim_start().strip_prefix(s)
        && rest.trim_start().starts_with(s)
    {
        // A repeated prefix should not suppress a distinct sentence that follows.
        let mut tail = rest.trim_start();
        while let Some(next) = tail.strip_prefix(s) {
            tail = next.trim_start();
        }
        if tail.is_empty() {
            return String::new();
        }
        return format!("{s} {tail}");
    }
    t.to_owned()
}
// Keep at most one idle microphone decoder. Captions use a separate thread budget.
#[derive(Default)]
pub(crate) struct WarmDecoder {
    idle: Arc<Mutex<Option<(Decoder, Instant)>>>,
}
impl WarmDecoder {
    pub(crate) fn acquire(&self, threads: usize) -> Result<Decoder> {
        if let Some((mut decoder, _)) = self.idle.lock().unwrap().take()
            && decoder.threads == threads
            && matches!(decoder.child.0.try_wait(), Ok(None))
        {
            return Ok(decoder);
        }
        Decoder::open(threads)
    }
    pub(crate) fn release(&self, decoder: Decoder) {
        let deadline = Instant::now() + Duration::from_secs(30);
        *self.idle.lock().unwrap() = Some((decoder, deadline));
        let weak = Arc::downgrade(&self.idle);
        thread::spawn(move || {
            thread::sleep(deadline.saturating_duration_since(Instant::now()));
            if let Some(idle) = weak.upgrade() {
                let mut slot = idle.lock().unwrap();
                if slot.as_ref().is_some_and(|(_, expiry)| *expiry == deadline) {
                    slot.take();
                }
            }
        });
    }
}
pub struct Decoder {
    threads: usize,
    child: Worker,
}
impl Decoder {
    pub fn open(threads: usize) -> Result<Self> {
        Ok(Self {
            threads,
            child: audio(&["--threads", &threads.to_string()])?,
        })
    }
    pub fn decode(&mut self, pcm: &[i16], lang: usize, stop: &Stop) -> Result<String> {
        stop.check()?;
        ensure!(pcm.len() <= 400000 && lang < 3, "Invalid recording");
        if pcm.len() < 2880
            || pcm
                .chunks(160)
                .filter(|chunk| chunk.iter().any(|s| s.unsigned_abs() >= 350))
                .take(12)
                .count()
                < 12
        {
            return Ok(String::new());
        }
        let child = &mut self.child.0;
        let mut input = child.stdin.take().context("Decoder unavailable")?;
        let mut output = child.stdout.take().context("Decoder unavailable")?;
        let now = Instant::now();
        let n = pcm.len() + 8000;
        let mut data = Vec::with_capacity(n * 2 + 6);
        data.extend((n as i32).to_le_bytes());
        data.extend(LANG[lang].as_bytes());
        data.resize(8006, 0);
        for s in pcm {
            data.extend(s.to_le_bytes());
        }
        data.resize(6 + n * 2, 0);
        let task = thread::spawn(move || -> Result<_> {
            input.write_all(&data)?;
            let mut size = [0; 4];
            output.read_exact(&mut size)?;
            let len = u32::from_le_bytes(size) as usize;
            ensure!(len <= 65536, "Invalid decoder response");
            let mut buf = vec![0; len];
            output.read_exact(&mut buf)?;
            Ok((input, output, String::from_utf8(buf)?))
        });
        while !task.is_finished() {
            stop.check()?;
            ensure!(now.elapsed() < Duration::from_secs(45), Issue::Timeout);
            thread::sleep(Duration::from_millis(4));
        }
        let (input, output, text) = task
            .join()
            .map_err(|_| anyhow::anyhow!("Decoder stopped"))??;
        child.stdin = Some(input);
        child.stdout = Some(output);
        Ok(clean(&text, pcm.len()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires the recognition worker next to the test binary"]
    fn warm_decoder_reuses_only_matching_workers() {
        let warm = WarmDecoder::default();
        let decoder = warm.acquire(2).unwrap();
        let id = decoder.child.0.id();
        warm.release(decoder);
        let decoder = warm.acquire(2).unwrap();
        assert_eq!(id, decoder.child.0.id());
        warm.release(decoder);
        assert_ne!(id, warm.acquire(1).unwrap().child.0.id());
    }
    #[test]
    fn rejects_hallucinations() {
        assert_eq!(clean("Hello. Hello. Hello.", 16000), "");
        assert_eq!(clean("How are you?\nHow are you?", 16000), "How are you?");
        assert_eq!(clean("[BLANK_AUDIO]", 16000), "");
        assert_eq!(
            clean("Wait. Wait. Wait. We need more time.", 32000),
            "Wait. We need more time."
        );
    }
}
