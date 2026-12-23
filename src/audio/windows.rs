use super::{Clip, Mix, render};
use crate::stt::Stop;
use anyhow::{Context, Result, bail, ensure};
pub use cpal::Device;
use cpal::{
    FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use crossbeam_channel::{Receiver, Sender, bounded};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

pub fn devices(input: bool) -> Result<Vec<(String, Device)>> {
    let host = cpal::default_host();
    let list = if input {
        host.input_devices()?
    } else {
        host.output_devices()?
    };
    Ok(list.filter_map(|d| d.name().ok().map(|s| (s, d))).collect())
}
pub fn microphone(dev: &Device, tx: Sender<Vec<i16>>, failure: Arc<AtomicBool>) -> Result<Stream> {
    let config = dev.default_input_config()?;
    let cfg = config.config();
    let stream = match config.sample_format() {
        SampleFormat::F32 => capture::<f32>(dev, &cfg, tx, failure),
        SampleFormat::I16 => capture::<i16>(dev, &cfg, tx, failure),
        SampleFormat::I32 => capture::<i32>(dev, &cfg, tx, failure),
        SampleFormat::U16 => capture::<u16>(dev, &cfg, tx, failure),
        _ => bail!("Unsupported microphone format"),
    }?;
    stream.play()?;
    Ok(stream)
}
fn capture<T: SizedSample>(
    dev: &Device,
    cfg: &StreamConfig,
    tx: Sender<Vec<i16>>,
    failure: Arc<AtomicBool>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = cfg.channels as usize;
    let rate = cfg.sample_rate.0;
    let (mut phase, mut sum, mut n) = (0, 0f32, 0usize);
    let err = failure.clone();
    Ok(dev.build_input_stream(
        cfg,
        move |data: &[T], _| {
            let mut pcm = Vec::with_capacity(data.len() / channels + 1);
            for frame in data.chunks_exact(channels) {
                sum += frame.iter().map(|&s| s.to_sample::<f32>()).sum::<f32>() / channels as f32;
                n += 1;
                phase += 16000;
                if phase >= rate {
                    let sample = (sum / n as f32 * 32767.0) as i16;
                    while phase >= rate {
                        pcm.push(sample);
                        phase -= rate;
                    }
                    sum = 0.;
                    n = 0;
                }
            }
            if !pcm.is_empty() && tx.try_send(pcm).is_err() {
                failure.store(true, Ordering::Release);
            }
        },
        move |_| err.store(true, Ordering::Release),
        None,
    )?)
}
pub struct Player {
    _stream: Stream,
    rate: u32,
    tx: Sender<(Vec<f32>, Sender<()>)>,
    error: Arc<AtomicBool>,
}
impl Player {
    pub fn new(dev: &Device, stop: Stop) -> Result<Self> {
        let fmt = dev.default_output_config()?;
        let cfg = fmt.config();
        let (tx, rx) = bounded(1);
        let error = Arc::new(AtomicBool::new(false));
        let stream = match fmt.sample_format() {
            SampleFormat::F32 => output::<f32>(dev, &cfg, rx, error.clone(), stop),
            SampleFormat::I16 => output::<i16>(dev, &cfg, rx, error.clone(), stop),
            SampleFormat::I32 => output::<i32>(dev, &cfg, rx, error.clone(), stop),
            SampleFormat::U16 => output::<u16>(dev, &cfg, rx, error.clone(), stop),
            _ => bail!("Unsupported playback format"),
        }?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            rate: cfg.sample_rate.0,
            tx,
            error,
        })
    }
    pub fn play(&self, clip: &Clip, mix: Mix, stop: &Stop) -> Result<()> {
        let pcm = render(clip, self.rate, mix);
        stop.check()?;
        let limit = Instant::now() + Duration::from_secs(3 + pcm.len() as u64 / self.rate as u64);
        let (tx, rx) = bounded(1);
        self.tx
            .try_send((pcm, tx))
            .ok()
            .context("Playback unavailable")?;
        loop {
            stop.check()?;
            ensure!(
                Instant::now() < limit && !self.error.load(Ordering::Acquire),
                "Playback device stopped"
            );
            if rx.recv_timeout(Duration::from_millis(10)).is_ok() {
                return Ok(());
            }
        }
    }
}
fn output<T: SizedSample + FromSample<f32>>(
    dev: &Device,
    cfg: &StreamConfig,
    rx: Receiver<(Vec<f32>, Sender<()>)>,
    error: Arc<AtomicBool>,
    stop: Stop,
) -> Result<Stream> {
    let channels = cfg.channels as usize;
    let mut playing = None;
    let mut pos = 0;
    Ok(dev.build_output_stream(
        cfg,
        move |data: &mut [T], _| {
            if playing.is_none() {
                playing = rx.try_recv().ok();
                pos = 0;
            }
            data.fill(T::EQUILIBRIUM);
            if stop.stopped() {
                return;
            }
            if let Some((pcm, done)) = &playing {
                if pos == pcm.len() {
                    let _ = done.try_send(());
                    playing = None;
                    return;
                }
                for frame in data.chunks_exact_mut(channels) {
                    if pos == pcm.len() {
                        break;
                    }
                    frame.fill(T::from_sample(pcm[pos]));
                    pos += 1;
                }
            }
        },
        move |_| error.store(true, Ordering::Release),
        None,
    )?)
}
