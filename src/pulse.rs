use crate::{
    audio::{Clip, Mix, render},
    capture::Source,
    issue::Issue,
    stt::{Stop, Worker},
};
use anyhow::{Context, Result, ensure};
use crossbeam_channel::Sender;
use serde_json::Value;
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Device(String);

fn pactl(args: &[&str]) -> Result<String> {
    let output = Command::new("pactl")
        .args(args)
        .output()
        .context(Issue::Devices)?;
    ensure!(output.status.success(), Issue::Devices);
    String::from_utf8(output.stdout).context(Issue::Devices)
}

fn list(kind: &str) -> Result<Vec<Value>> {
    serde_json::from_str(&pactl(&["-f", "json", "list", kind])?).context(Issue::Devices)
}

pub fn devices(input: bool) -> Result<Vec<(String, Device)>> {
    let default = pactl(&[if input {
        "get-default-source"
    } else {
        "get-default-sink"
    }])?;
    let mut devices = vec![];
    for item in list(if input { "sources" } else { "sinks" })? {
        let name = item["name"].as_str().context(Issue::Devices)?;
        if input && (name.ends_with(".monitor") || name == "aspa_mic") {
            continue;
        }
        let label = item["description"].as_str().unwrap_or(name);
        devices.push((label.to_owned(), Device(name.into())));
    }
    devices.sort_by_key(|(_, dev)| dev.0 != default.trim());
    Ok(devices)
}

fn record(device: &str, stream: Option<u32>) -> Result<Worker> {
    let mut cmd = Command::new("parec");
    cmd.args([
        "--raw",
        "--channels=1",
        "--format=s16le",
        "--rate=16000",
        "--latency-msec=40",
        "--client-name=Aspa",
        "--device",
        device,
    ]);
    if let Some(index) = stream {
        cmd.arg(format!("--monitor-stream={index}"));
    }
    Ok(Worker(
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context(Issue::Devices)?,
    ))
}

pub fn microphone(dev: &Device, tx: Sender<Vec<i16>>, failed: Arc<AtomicBool>) -> Result<Worker> {
    let mut child = record(&dev.0, None)?;
    let mut pipe = child.0.stdout.take().context(Issue::Mic)?;
    thread::spawn(move || {
        let mut buf = [0; 640];
        while pipe.read_exact(&mut buf).is_ok() {
            let frame = buf
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| i16::from_le_bytes(*s))
                .collect();
            if tx.send(frame).is_err() {
                return;
            }
        }
        failed.store(true, Ordering::Release);
    });
    Ok(child)
}

fn app_stream(source: Source, streams: &[Value]) -> Result<(u32, u64)> {
    let names: &[&str] = match source {
        Source::Discord => &[
            "discord",
            "discordcanary",
            "discordptb",
            "discord-canary",
            "discord-ptb",
        ],
        Source::Teams => &["teams", "teams-for-linux", "microsoft teams"],
        Source::Slack => &["slack"],
        Source::Chrome => &[
            "chrome",
            "google chrome",
            "google-chrome",
            "chromium",
            "chromium-browser",
        ],
        Source::Edge => &["msedge", "microsoft edge", "microsoft-edge"],
        Source::Firefox => &["firefox", "firefox-esr"],
        Source::Brave => &["brave", "brave-browser", "brave browser"],
        Source::Opera => &["opera", "opera-stable"],
        Source::System => anyhow::bail!(Issue::CaptureLost),
    };
    let matches = |s: &&Value| {
        let properties = &s["properties"];
        ["application.process.binary", "application.name"]
            .iter()
            .any(|key| {
                properties[key]
                    .as_str()
                    .is_some_and(|app| names.iter().any(|name| name.eq_ignore_ascii_case(app)))
            })
    };
    let mut candidates = streams.iter().filter(matches);
    let first = candidates.next().context(if source == Source::Discord {
        Issue::DiscordClosed
    } else {
        Issue::AppClosed
    })?;
    ensure!(candidates.next().is_none(), Issue::MultipleApps);
    let index = first["index"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .context(Issue::CaptureLost)?;
    ensure!(index != u32::MAX, Issue::CaptureLost);
    Ok((index, first["sink"].as_u64().context(Issue::CaptureLost)?))
}

impl Source {
    pub fn start(self, playback: Option<&Device>) -> Result<Worker> {
        let sinks = list("sinks")?;
        let (sink, stream) = if self == Source::System {
            let default = pactl(&["get-default-sink"])?;
            let sink = sinks
                .iter()
                .find(|s| s["name"] == default.trim())
                .context(Issue::CaptureLost)?;
            ensure!(
                playback.is_none_or(|dev| dev.0 != default.trim()),
                Issue::MonitorOutput
            );
            (sink, None)
        } else {
            let (index, sink_id) = app_stream(self, &list("sink-inputs")?)?;
            let sink = sinks
                .iter()
                .find(|s| s["index"] == sink_id)
                .context(Issue::CaptureLost)?;
            (sink, Some(index))
        };
        // Never substitute the default input when a playback monitor is missing.
        let monitor = sink["monitor_source"]
            .as_str()
            .filter(|s| !s.is_empty())
            .context(Issue::CaptureLost)?;
        record(monitor, stream)
    }
}

pub struct Player(Device);
impl Player {
    pub fn new(dev: &Device, stop: Stop) -> Result<Self> {
        stop.check()?;
        Ok(Self(dev.clone()))
    }
    pub fn play(&self, clip: &Clip, mix: Mix, stop: &Stop) -> Result<()> {
        let pcm = render(clip, 24000, mix);
        stop.check()?;
        let limit = Instant::now() + Duration::from_secs(4 + pcm.len() as u64 / 24000);
        let mut child = Worker(
            Command::new("pacat")
                .args([
                    "--playback",
                    "--raw",
                    "--rate=24000",
                    "--channels=1",
                    "--format=s16le",
                    "--latency-msec=40",
                    "--client-name=Aspa",
                    "--device",
                    &self.0.0,
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
        );
        let mut pipe = child.0.stdin.take().context(Issue::Playback)?;
        // Writing can block on a suspended sink. Dropping the child interrupts the writer.
        let writer = thread::spawn(move || {
            let bytes: Vec<u8> = pcm
                .into_iter()
                .flat_map(|sample| ((sample * 32767.) as i16).to_le_bytes())
                .collect();
            pipe.write_all(&bytes)
        });
        loop {
            stop.check()?;
            ensure!(Instant::now() < limit, Issue::Playback);
            if let Some(status) = child.0.try_wait()? {
                ensure!(status.success(), Issue::Playback);
                writer.join().map_err(|_| Issue::Playback)??;
                return Ok(());
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn source_selection_never_widens_capture() {
        let streams = [
            json!({"index":15,"sink":2,"properties":{"application.name":"Discord"}}),
            json!({"index":23,"sink":3,"properties":{"application.process.binary":"firefox"}}),
        ];
        assert_eq!(app_stream(Source::Discord, &streams).unwrap(), (15, 2));
        assert_eq!(app_stream(Source::Firefox, &streams).unwrap(), (23, 3));
        assert!(app_stream(Source::Chrome, &streams).is_err());
        let browsers = [
            json!({"index":25,"sink":3,"properties":{"application.process.binary":"brave"}}),
            json!({"index":26,"sink":3,"properties":{"application.process.binary":"opera"}}),
        ];
        assert_eq!(app_stream(Source::Brave, &browsers).unwrap(), (25, 3));
        assert_eq!(app_stream(Source::Opera, &browsers).unwrap(), (26, 3));
        assert!(app_stream(Source::Chrome, &browsers).is_err());
        let duplicate = [streams[0].clone(), streams[0].clone()];
        assert_eq!(
            Issue::from_error(&app_stream(Source::Discord, &duplicate).unwrap_err()),
            Issue::MultipleApps
        );
    }
}
