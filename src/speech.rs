use crate::{
    audio::Clip,
    language::{LANG, client},
    memory::Memory,
    stt::Stop,
};
use anyhow::{Context, Result, ensure};
use edge_tts_rust::{DEFAULT_OUTPUT_FORMAT_MP3, EdgeTtsClient, SpeakOptions};
use std::{
    io::{Cursor, Read},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream,
    meta::MetadataOptions, probe::Hint,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Auto,
    Andrew,
    Brian,
    Google,
    Local,
}

#[cfg(windows)]
pub const LOCAL_NAME: &str = "Windows";
#[cfg(target_os = "linux")]
pub const LOCAL_NAME: &str = "eSpeak NG";

pub fn parts(mut text: &str) -> Vec<&str> {
    let mut items = vec![];
    text = text.trim();
    while !text.is_empty() {
        let mut end = 0;
        let mut word = 0;
        let mut size = 0;
        let limit = if items.is_empty() { 68 } else { 165 };
        for (i, c) in text.char_indices() {
            size += c.len_utf16();
            if size > 180 {
                break;
            }
            end = i + c.len_utf8();
            if c.is_whitespace() {
                word = end;
            }
            if size >= 18 && ".!?…\n".contains(c) {
                break;
            }
            if size >= limit && word > 0 {
                end = word;
                break;
            }
        }
        items.push(text[..end].trim());
        text = text[end..].trim_start();
    }
    items
}
fn mp3(data: Vec<u8>) -> Result<Clip> {
    let src = MediaSourceStream::new(Box::new(Cursor::new(data)), Default::default());
    let mut reader = symphonia::default::get_probe()
        .format(
            Hint::new().with_extension("mp3"),
            src,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )?
        .format;
    let track = reader.default_track().context("No speech track")?;
    let mut decoder =
        symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let mut pcm = Vec::new();
    let mut rate = 0;
    loop {
        let packet = match reader.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(e) => return Err(e.into()),
        };
        let audio = decoder.decode(&packet)?;
        let spec = *audio.spec();
        rate = spec.rate;
        ensure!(
            (8000..=48000).contains(&rate) && pcm.len() <= rate as usize * 90,
            "Invalid audio"
        );
        let mut samples = SampleBuffer::<f32>::new(audio.capacity() as u64, spec);
        samples.copy_interleaved_ref(audio);
        pcm.extend(
            samples
                .samples()
                .iter()
                .step_by(spec.channels.count())
                .copied(),
        );
    }
    ensure!(!pcm.is_empty(), "Empty audio");
    Ok(Clip {
        samples: pcm.into(),
        rate,
    })
}

pub struct Synth {
    http: ureq::Agent,
    memory: Arc<Memory>,
    retry: Mutex<Instant>,
    edge_client: EdgeTtsClient,
    rt: tokio::runtime::Runtime,
}
impl Synth {
    pub fn new() -> Result<Self> {
        Self::with_memory(Arc::default())
    }
    pub(crate) fn with_memory(memory: Arc<Memory>) -> Result<Self> {
        let edge_client = EdgeTtsClient::builder()
            .ws_warmup(false)
            .ws_pool_size(1)
            .connect_timeout(Duration::from_secs(4))
            .build()?;
        Ok(Self {
            edge_client,
            http: client(),
            memory,
            retry: Mutex::new(Instant::now()),
            rt: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?,
        })
    }
    pub fn get(&self, text: &str, lang: usize, voice: Voice, stop: &Stop) -> Result<(Voice, Clip)> {
        ensure!(
            lang < 3 && !text.is_empty() && text.encode_utf16().count() <= 180,
            "Invalid speech segment"
        );
        stop.check()?;
        // Automatic mode only stores Andrew here. Its fallbacks use their own keys.
        let requested = if voice == Voice::Auto {
            Voice::Andrew
        } else {
            voice
        };
        let k = format!("{lang}{requested:?}:{text}");
        if let Some(c) = self.memory.voice(&k) {
            return Ok((requested, c));
        }
        let start = Instant::now();
        let clip = match voice {
            Voice::Auto => {
                if *self.retry.lock().unwrap() <= Instant::now() {
                    match self.edge(text, Voice::Andrew, 1200, stop) {
                        Ok(c) => {
                            stop.check()?;
                            self.memory.remember_voice(
                                k,
                                c.clone(),
                                start.elapsed().as_millis() as u64,
                            );
                            return Ok((Voice::Andrew, c));
                        }
                        Err(_) => {
                            stop.check()?;
                            *self.retry.lock().unwrap() = Instant::now() + Duration::from_secs(60)
                        }
                    }
                }
                return self
                    .get(text, lang, Voice::Google, stop)
                    .or_else(|_| self.get(text, lang, Voice::Local, stop));
            }
            Voice::Google => {
                let response = self
                    .http
                    .get("https://translate.google.com/translate_tts")
                    .query("ie", "UTF-8")
                    .query("client", "tw-ob")
                    .query("tl", LANG[lang])
                    .query("q", text)
                    .call()
                    .map_err(|_| anyhow::anyhow!("Google speech unavailable"))?;
                ensure!(
                    response.content_type().starts_with("audio/"),
                    "Google speech unavailable"
                );
                let mut data = Vec::new();
                response
                    .into_reader()
                    .take(2097153)
                    .read_to_end(&mut data)?;
                ensure!(data.len() <= 2097152, "Audio too large");
                mp3(data)?
            }
            Voice::Local => crate::local_voice::speak(text, lang)?,
            _ => self.edge(text, voice, 12000, stop)?,
        };
        stop.check()?;
        self.memory
            .remember_voice(k, clip.clone(), start.elapsed().as_millis() as u64);
        Ok((voice, clip))
    }
    fn edge(&self, text: &str, voice: Voice, ms: u64, stop: &Stop) -> Result<Clip> {
        let result = self.rt.block_on(async {
            let request = async {
                let options = microsoft_options(voice);
                // The player only sees complete segments, so retries cannot replay a spoken prefix.
                for delay in [100, 300, 500] {
                    match self.edge_client.synthesize(text, options.clone()).await {
                        Err(error) if transient(&error) && !stop.stopped() => {
                            tokio::time::sleep(Duration::from_millis(delay)).await;
                        }
                        result => return result,
                    }
                }
                self.edge_client.synthesize(text, options).await
            };
            let mut pending =
                std::pin::pin!(tokio::time::timeout(Duration::from_millis(ms), request));
            loop {
                stop.check()?;
                if let Ok(result) =
                    tokio::time::timeout(Duration::from_millis(40), &mut pending).await
                {
                    break result
                        .context(crate::issue::Issue::MicrosoftTimeout)?
                        .context("Microsoft speech unavailable");
                }
            }
        })?;
        ensure!(result.audio.len() <= 2097152, "Audio too large");
        mp3(result.audio)
    }
}

fn transient(error: &edge_tts_rust::Error) -> bool {
    use edge_tts_rust::Error;
    use std::{error::Error as _, io::ErrorKind};
    if matches!(
        error,
        Error::NoAudioReceived
            | Error::UnexpectedResponse(
                "websocket closed before turn end"
                    | "websocket receive timeout"
                    | "websocket connect timeout"
            )
    ) {
        return true;
    }
    let mut source = error.source();
    while let Some(cause) = source {
        if let Some(io) = cause.downcast_ref::<std::io::Error>() {
            return matches!(
                io.kind(),
                ErrorKind::ConnectionReset
                    | ErrorKind::ConnectionAborted
                    | ErrorKind::BrokenPipe
                    | ErrorKind::UnexpectedEof
                    | ErrorKind::TimedOut
            );
        }
        source = cause.source();
    }
    false
}

fn microsoft_options(voice: Voice) -> SpeakOptions {
    let name = match voice {
        Voice::Andrew => "en-US-AndrewMultilingualNeural",
        Voice::Brian => "en-US-BrianMultilingualNeural",
        _ => unreachable!("Only Microsoft voices use this client"),
    };
    SpeakOptions {
        voice: name.into(),
        output_format: DEFAULT_OUTPUT_FORMAT_MP3.into(),
        ..Default::default()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_reuses_andrew_without_changing_brian() {
        let synth = Synth::new().unwrap();
        let stop = Stop::default();
        for (voice, sample) in [(Voice::Andrew, 0.2), (Voice::Brian, 0.4)] {
            synth.memory.remember_voice(
                format!("1{voice:?}:Hello"),
                Clip {
                    samples: vec![sample].into(),
                    rate: 24000,
                },
                10,
            );
        }
        for (voice, expected, sample) in [
            (Voice::Auto, Voice::Andrew, 0.2),
            (Voice::Brian, Voice::Brian, 0.4),
            (Voice::Andrew, Voice::Andrew, 0.2),
        ] {
            let (actual, clip) = synth.get("Hello", 1, voice, &stop).unwrap();
            assert_eq!(actual, expected);
            assert_eq!(clip.samples[0], sample);
        }
    }

    #[test]
    fn retry_only_transient_microsoft_errors() {
        use edge_tts_rust::Error;
        assert!(transient(&Error::NoAudioReceived));
        assert!(transient(&Error::Io(
            std::io::ErrorKind::ConnectionReset.into()
        )));
        assert!(!transient(&Error::Io(
            std::io::ErrorKind::PermissionDenied.into()
        )));
        assert!(!transient(&Error::InvalidVoice(String::new())));
    }

    #[test]
    fn microsoft_voices_use_distinct_multilingual_profiles() {
        for (voice, expected) in [(Voice::Andrew, "Andrew"), (Voice::Brian, "Brian")] {
            let options = microsoft_options(voice);
            options.validate().unwrap();
            assert_eq!(options.voice, format!("en-US-{expected}MultilingualNeural"));
            assert_eq!(options.output_format, "audio-24khz-48kbitrate-mono-mp3");
        }
    }

    #[test]
    fn preserves_unicode() {
        for s in [
            "olá mundo! ".repeat(70),
            "Привет, как дела? ".repeat(45),
            "😀".repeat(500),
        ] {
            let parts = parts(&s);
            assert!(
                parts
                    .iter()
                    .all(|s| !s.is_empty() && s.encode_utf16().count() <= 180)
            );
            assert_eq!(parts.concat().replace(' ', ""), s.replace(' ', ""));
        }
    }
    #[test]
    fn invalid_mp3() {
        assert!(mp3(vec![0; 4096]).is_err());
    }
}
