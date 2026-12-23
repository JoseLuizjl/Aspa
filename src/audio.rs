use std::sync::Arc;

#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
pub use crate::pulse::{Device, Player, devices, microphone};
#[cfg(windows)]
pub use windows::{Device, Player, devices, microphone};

#[derive(Clone)]
pub struct Clip {
    pub samples: Arc<[f32]>,
    pub rate: u32,
}
#[derive(Clone, Copy)]
pub struct Mix {
    pub pitch: i32,
    pub speed: f32,
    pub volume: f32,
}
impl Default for Mix {
    fn default() -> Self {
        Self {
            pitch: 0,
            speed: 1.,
            volume: 1.,
        }
    }
}

// Match overlap by waveform similarity to avoid phase jumps on voiced sounds.
fn stretch(x: &[f32], rate: u32, speed: f32) -> Vec<f32> {
    let hop = rate as usize / 80;
    if (speed - 1.).abs() < 0.001 || x.len() < hop * 3 {
        return x.to_vec();
    }
    let len = (x.len() as f32 / speed) as usize;
    let mut y = vec![0.; len + 2 * hop];
    y[..2 * hop].copy_from_slice(&x[..2 * hop]);
    for pos in (hop..len).step_by(hop) {
        let center = (pos as f32 * speed) as usize;
        let hi = (center + hop / 2).min(x.len() - 2 * hop);
        let lo = center.saturating_sub(hop / 2).min(hi);
        let mut best = hi;
        let mut score = f32::MAX;
        for i in (lo..=hi).step_by(2) {
            let diff = (0..hop)
                .step_by(4)
                .map(|j| (x[i + j] - y[pos + j]).powi(2))
                .sum::<f32>();
            if diff < score {
                score = diff;
                best = i;
            }
        }
        for j in 0..hop {
            let a = j as f32 / hop as f32;
            y[pos + j] = y[pos + j] * (1. - a) + x[best + j] * a;
        }
        y[pos + hop..pos + 2 * hop].copy_from_slice(&x[best + hop..best + 2 * hop]);
    }
    y.truncate(len);
    y
}
pub fn render(clip: &Clip, out: u32, m: Mix) -> Vec<f32> {
    let pitch = 2f32.powf(m.pitch as f32 / 12.);
    let pcm = stretch(&clip.samples, clip.rate, m.speed / pitch);
    let step = clip.rate as f64 * pitch as f64 / out as f64;
    (0..(pcm.len() as f64 / step) as usize)
        .map(|i| {
            let p = i as f64 * step;
            let k = p as usize;
            let a = pcm[k];
            let b = pcm.get(k + 1).copied().unwrap_or(a);
            ((a + (b - a) * p.fract() as f32) * m.volume).clamp(-1., 1.)
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speed_pitch_and_volume() {
        let clip = Clip {
            samples: vec![0.4; 16000].into(),
            rate: 16000,
        };
        for pitch in [-6, 0, 6] {
            let y = render(
                &clip,
                48000,
                Mix {
                    pitch,
                    speed: 1.5,
                    volume: 0.5,
                },
            );
            assert!(y.len().abs_diff(32000) < 8);
            assert!(y.iter().all(|v| (*v - 0.2).abs() < 0.001));
        }
    }
}
