use crate::{
    audio::{self, Mix, Player},
    capture::Source,
    gate::{FRAME, Gate},
    issue::Issue,
    language::Translator,
    memory::Memory,
    speech::{Synth, Voice, parts},
    stt::{Decoder, Stop, WarmDecoder},
};
use anyhow::{Context, Result, bail, ensure};
use crossbeam_channel::{Receiver, Sender, bounded};
use std::{
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dictate,
    Auto,
    Caption(Source),
    Translate,
    Speak,
    Replay,
}
impl Mode {
    pub fn captions(self) -> bool {
        matches!(self, Self::Caption(_))
    }
    fn plays(self, has_output: bool) -> bool {
        match self {
            Self::Caption(_) => has_output,
            Self::Translate | Self::Dictate => false,
            _ => true,
        }
    }
}
enum AudioChunk {
    Preview(Vec<i16>),
    Final(Vec<i16>),
}

pub enum Update {
    Preview(String),
    Untranslated(String),
    Heard(String, u128),
    Translated(String, String, u128),
    Playing(Voice, u128),
    Done(Result<()>),
}
pub struct Services {
    pub translator: Translator,
    pub synth: Synth,
    pub memory: Arc<Memory>,
    warm: WarmDecoder,
}
impl Services {
    pub fn new() -> Result<Self> {
        Self::with_memory(Arc::default())
    }
    pub fn with_memory(memory: Arc<Memory>) -> Result<Self> {
        Ok(Self {
            translator: Translator::with_memory(memory.clone()),
            synth: Synth::with_memory(memory.clone())?,
            memory,
            warm: WarmDecoder::default(),
        })
    }
}
pub struct Job {
    pub mode: Mode,
    pub from: usize,
    pub to: usize,
    pub voice: Voice,
    pub mix: Mix,
    pub input: Option<audio::Device>,
    pub output: Option<audio::Device>,
    pub text: String,
    pub services: Arc<Services>,
}
pub struct Session {
    pub from: usize,
    pub to: usize,
    pub stop: Stop,
    pub finish: Stop,
    pub rx: Receiver<Update>,
    pub mode: Mode,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}
impl Job {
    pub fn start(mut self) -> Session {
        let (tx, rx) = crossbeam_channel::unbounded();
        let stop = Stop::default();
        let finish = Stop::default();
        let mode = self.mode;
        let state = Session {
            from: self.from,
            to: self.to,
            stop: stop.clone(),
            finish: finish.clone(),
            rx,
            mode,
        };
        thread::spawn(move || {
            // Never let incoming captions populate the user's persistent memory.
            let result = (|| {
                if self.mode.captions() {
                    self.services = Arc::new(Services::new()?);
                }
                self.run(&tx, &stop, &finish)
            })();
            stop.cancel();
            let _ = tx.send(Update::Done(result));
        });
        state
    }
    fn run(&self, tx: &Sender<Update>, stop: &Stop, finish: &Stop) -> Result<()> {
        let (phrases, rx) = bounded(if self.mode.captions() { 5 } else { 2 });
        let (texts, results) = bounded(1);
        let (recognized, decoded) = bounded(if self.mode.captions() { 4 } else { 1 });
        let mut player = None;
        if !matches!(
            self.mode,
            Mode::Dictate | Mode::Translate | Mode::Caption(_)
        ) {
            ensure!(self.output.is_some(), Issue::SelectOutput);
        }
        if matches!(self.mode, Mode::Auto | Mode::Dictate) {
            ensure!(self.input.is_some(), Issue::SelectMic);
        }
        thread::scope(|scope| -> Result<()> {
            let capture = matches!(self.mode, Mode::Dictate | Mode::Caption(_) | Mode::Auto);
            if capture {
                let stop = stop.clone();
                let error = tx.clone();
                scope.spawn(move || {
                    if let Err(e) = self.listen(phrases, &stop, finish) {
                        let _ = error.send(Update::Done(Err(e)));
                        stop.cancel();
                    }
                });
            } else {
                drop(phrases);
            }
            let stop_worker = stop.clone();
            let error = tx.clone();
            scope.spawn(move || {
                let result = (|| -> Result<()> {
                    if !capture {
                        recognized.send((self.text.clone(), 0))?;
                        return Ok(());
                    }
                    let threads =
                        decoder_threads(self.mode, thread::available_parallelism()?.get());
                    let mut decoder = if self.mode.captions() {
                        Decoder::open(threads)?
                    } else {
                        self.services.warm.acquire(threads)?
                    };
                    while let Ok(chunk) = rx.recv() {
                        let pcm = match chunk {
                            AudioChunk::Final(pcm) => pcm,
                            AudioChunk::Preview(pcm) => {
                                // Never queue speculative work behind a completed phrase.
                                if rx.is_empty() && recognized.is_empty() {
                                    let draft = decoder
                                        .decode(&pcm, self.from, &stop_worker)
                                        .map_err(|e| Issue::Decode.wrap(e))?;
                                    if !draft.is_empty() && rx.is_empty() {
                                        tx.send(Update::Preview(draft))?;
                                    }
                                }
                                continue;
                            }
                        };
                        stop_worker.check()?;
                        let start = Instant::now();
                        let text = decoder
                            .decode(&pcm, self.from, &stop_worker)
                            .map_err(|e| Issue::Decode.wrap(e))?;
                        if text.is_empty() {
                            ensure!(self.mode != Mode::Dictate, Issue::Silence);
                            if self.mode.captions() {
                                tx.send(Update::Preview(String::new()))?;
                            }
                            continue;
                        }
                        let elapsed = start.elapsed().as_millis();
                        if self.mode == Mode::Dictate {
                            tx.send(Update::Heard(text, elapsed))?;
                            break;
                        }
                        recognized.send((text, elapsed))?;
                    }
                    if !self.mode.captions() {
                        self.services.warm.release(decoder);
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    let _ = error.send(Update::Done(Err(e)));
                    stop_worker.cancel();
                }
                drop(recognized);
            });
            let translation_stop = stop.clone();
            scope.spawn(move || {
                while let Ok((text, ms)) = decoded.recv() {
                    if translation_stop.stopped() {
                        break;
                    }
                    if capture && tx.send(Update::Heard(text.clone(), ms)).is_err() {
                        break;
                    }
                    if let Err(e) = self.translate(text, &texts, tx, &translation_stop) {
                        let _ = tx.send(Update::Done(Err(e)));
                        translation_stop.cancel();
                        break;
                    }
                }
                drop(texts);
            });
            let result = (|| -> Result<()> {
                while let Ok((text, translated, ms)) = results.recv() {
                    stop.check()?;
                    if !self.mode.captions() {
                        tx.send(Update::Translated(text, translated.clone(), ms))?;
                    }
                    if self.mode.plays(self.output.is_some()) {
                        self.say(&translated, &mut player, tx, stop)?;
                    }
                }
                Ok(())
            })();
            drop(results);
            stop.cancel();
            result
        })
    }
    fn translate(
        &self,
        text: String,
        tx: &Sender<(String, String, u128)>,
        updates: &Sender<Update>,
        stop: &Stop,
    ) -> Result<()> {
        stop.check()?;
        let start = Instant::now();
        let t = if self.mode == Mode::Replay {
            text.clone()
        } else {
            match self
                .services
                .translator
                .translate(&text, self.from, self.to)
            {
                Ok(value) => value,
                Err(err) => {
                    let err = Issue::Translation.wrap(err);
                    if self.mode.captions() && Issue::from_error(&err) == Issue::Translation {
                        updates.send(Update::Untranslated(text))?;
                        return Ok(());
                    }
                    return Err(err);
                }
            }
        };
        let elapsed = start.elapsed().as_millis();
        // A caption can be read while the previous phrase is still playing.
        if self.mode.captions() {
            updates.send(Update::Translated(text.clone(), t.clone(), elapsed))?;
            if self.output.is_none() {
                return Ok(());
            }
        }
        tx.send((text, t, elapsed))?;
        Ok(())
    }
    fn say(
        &self,
        text: &str,
        player: &mut Option<Player>,
        tx: &Sender<Update>,
        stop: &Stop,
    ) -> Result<()> {
        let start = Instant::now();
        let (send, recv) = bounded(1);
        thread::scope(|scope| -> Result<()> {
            scope.spawn(move || {
                for part in parts(text) {
                    if stop.stopped() {
                        break;
                    }
                    let result = self.services.synth.get(part, self.to, self.voice, stop);
                    let failed = result.is_err();
                    if send.send(result).is_err() || failed {
                        break;
                    }
                }
            });
            let result = (|| -> Result<()> {
                if player.is_none() {
                    *player = Some(
                        Player::new(
                            self.output.as_ref().context(Issue::SelectOutput)?,
                            stop.clone(),
                        )
                        .context(if self.mode.captions() {
                            Issue::CaptionOutput
                        } else {
                            Issue::Playback
                        })?,
                    );
                }
                for (i, item) in recv.iter().enumerate() {
                    let (voice, clip) = item.map_err(|e| {
                        if self.mode.captions() {
                            return e.context(Issue::CaptionVoice);
                        }
                        let issue = match self.voice {
                            Voice::Local => Issue::LocalSpeech,
                            Voice::Andrew | Voice::Brian => Issue::MicrosoftVoice,
                            _ => Issue::Speech,
                        };
                        issue.wrap(e)
                    })?;
                    if i == 0 {
                        tx.send(Update::Playing(voice, start.elapsed().as_millis()))?;
                    }
                    player
                        .as_ref()
                        .unwrap()
                        .play(&clip, self.mix, stop)
                        .context(if self.mode.captions() {
                            Issue::CaptionOutput
                        } else {
                            Issue::Playback
                        })?;
                }
                Ok(())
            })();
            drop(recv);
            result
        })
    }
    fn listen(&self, phrases: Sender<AudioChunk>, stop: &Stop, finish: &Stop) -> Result<()> {
        let (send, recv) = bounded(64);
        let failed = Arc::new(AtomicBool::new(false));
        let mut mic = None;
        let mut loopback = None;
        if let Mode::Caption(source) = self.mode {
            #[cfg(target_os = "linux")]
            let mut child = source.start(self.output.as_ref())?;
            #[cfg(windows)]
            let mut child = source.start()?;
            let mut pipe = child.0.stdout.take().context(source.lost())?;
            loopback = Some(child);
            thread::spawn(move || {
                let mut buf = [0; 640];
                while pipe.read_exact(&mut buf).is_ok() {
                    let frame = buf
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|b| i16::from_le_bytes([b[0], b[1]]))
                        .collect();
                    if send.send(frame).is_err() {
                        break;
                    }
                }
            });
        } else {
            mic = Some(
                audio::microphone(
                    self.input.as_ref().context(Issue::SelectMic)?,
                    send,
                    failed.clone(),
                )
                .context(Issue::Mic)?,
            );
        }
        let mut gate = if self.mode.captions() {
            Gate::for_captions()
        } else {
            Gate::default()
        };
        let mut frame = [0i16; FRAME];
        let mut used = 0;
        let mut dictation = Vec::new();
        let start = Instant::now();
        while !stop.stopped() {
            ensure!(!failed.load(Ordering::Acquire), Issue::MicLost);
            if self.mode == Mode::Dictate
                && (finish.stopped()
                    || dictation.len() >= 400000
                    || start.elapsed().as_secs() >= 25)
            {
                dictation.truncate(400000);
                phrases.send(AudioChunk::Final(dictation))?;
                break;
            }
            match recv.recv_timeout(Duration::from_millis(25)) {
                Ok(samples) if self.mode == Mode::Dictate => dictation.extend(samples),
                Ok(samples) => {
                    for s in samples {
                        frame[used] = s;
                        used += 1;
                        if used == FRAME {
                            used = 0;
                            if let Some(pcm) = gate.push(&frame) {
                                ensure!(
                                    phrases.try_send(AudioChunk::Final(pcm)).is_ok(),
                                    if self.mode.captions() {
                                        Issue::CaptionBacklog
                                    } else {
                                        Issue::Backlog
                                    }
                                );
                            } else if phrases.is_empty()
                                && let Some(preview) = gate.preview()
                            {
                                let _ = phrases.try_send(AudioChunk::Preview(preview));
                            }
                        }
                    }
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                Err(_) => bail!(match self.mode {
                    Mode::Caption(source) => source.lost(),
                    _ => Issue::MicLost,
                }),
            }
        }
        drop((mic, loopback));
        Ok(())
    }
}
fn decoder_threads(mode: Mode, cpus: usize) -> usize {
    // Captions can run alongside the microphone and should leave room for it.
    let max = if mode.captions() { 2 } else { 4 };
    cpus.clamp(1, max)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_captions_bypass_the_playback_queue() {
        let job = Job {
            mode: Mode::Caption(Source::Chrome),
            from: 1,
            to: 1,
            voice: Voice::Local,
            mix: Mix::default(),
            input: None,
            output: None,
            text: String::new(),
            services: Arc::new(Services::new().unwrap()),
        };
        let (updates, ui) = bounded(1);
        let (texts, playback) = bounded(1);
        job.translate("Hello".into(), &texts, &updates, &Stop::default())
            .unwrap();
        assert!(
            matches!(ui.try_recv(), Ok(Update::Translated(src, dst, _)) if src == "Hello" && dst == "Hello")
        );
        assert!(playback.is_empty());
    }

    #[test]
    fn translation_failure_preserves_the_original_and_allows_the_next_caption() {
        let job = Job {
            mode: Mode::Caption(Source::Brave),
            from: 1,
            to: 0,
            voice: Voice::Local,
            mix: Mix::default(),
            input: None,
            output: None,
            text: String::new(),
            services: Arc::new(Services::new().unwrap()),
        };
        let (updates, ui) = bounded(2);
        let (texts, playback) = bounded(1);
        let stop = Stop::default();
        // Exceed the translator's input limit to exercise failure without network access.
        let original = "a".repeat(1001);
        job.translate(original.clone(), &texts, &updates, &stop)
            .unwrap();
        job.translate("Yes.".into(), &texts, &updates, &stop)
            .unwrap();
        assert!(matches!(ui.try_recv(),Ok(Update::Untranslated(text)) if text==original));
        assert!(matches!(ui.try_recv(),Ok(Update::Translated(_,dst,_)) if dst=="Sim."));
        assert!(playback.is_empty());
    }

    #[test]
    fn caption_speech_is_opt_in() {
        for source in crate::capture::SOURCES {
            let mode = Mode::Caption(source);
            assert!(mode.captions());
            assert!(!mode.plays(false));
            assert!(mode.plays(true));
        }
        assert!(!Mode::Translate.plays(true));
    }

    #[test]
    fn limits_concurrent_recognition() {
        assert_eq!(decoder_threads(Mode::Auto, 8), 4);
        assert_eq!(decoder_threads(Mode::Dictate, 1), 1);
        assert_eq!(decoder_threads(Mode::Caption(Source::Discord), 8), 2);
    }
}
