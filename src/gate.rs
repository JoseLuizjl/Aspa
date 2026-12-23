//! Endpoint detection for mono 16 kHz PCM.
use std::collections::VecDeque;

pub const FRAME: usize = 320;
#[derive(Default)]
pub struct Gate {
    lead: VecDeque<i16>,
    noise: f32,
    voiced: usize,
    active: Vec<i16>,
    frames: usize,
    quiet: usize,
    captions: bool,
    peak: f32,
    last_preview: usize,
}
impl Gate {
    pub fn for_captions() -> Self {
        Self {
            captions: true,
            ..Self::default()
        }
    }

    // Preview a growing phrase without consuming the final recognition buffer.
    pub fn preview(&mut self) -> Option<Vec<i16>> {
        if !self.captions
            || self.quiet != 0
            || self.frames < self.last_preview + 65
            || self.frames > 265
        {
            return None;
        }
        self.last_preview = self.frames;
        let mut pcm = self.active.clone();
        boost_quiet(&mut pcm);
        Some(pcm)
    }

    pub fn push(&mut self, samples: &[i16; FRAME]) -> Option<Vec<i16>> {
        let talking = !self.active.is_empty();
        let power = samples.iter().map(|&s| (s as f32).powi(2)).sum::<f32>() / FRAME as f32;
        let threshold = if self.captions {
            if talking {
                (self.peak * 0.065).clamp(32., 140.).max(self.noise * 1.8)
            } else {
                70f32.max(self.noise * 3.2)
            }
        } else if talking {
            132f32.max(self.noise * 1.8)
        } else {
            262f32.max(self.noise * 3.2)
        };
        let speech = power >= threshold * threshold;
        if self.captions && speech {
            self.peak = (self.peak * 0.98).max(power.sqrt());
        }
        if !talking {
            if self.lead.len() == 10 * FRAME {
                self.lead.drain(..FRAME);
            }
            self.lead.extend(samples);
            if !speech {
                self.noise += 0.03 * (power.sqrt() - self.noise);
            }
            self.voiced = if speech {
                self.voiced + 1
            } else {
                self.voiced.saturating_sub(1)
            };
            if self.voiced == 0 {
                self.peak = 0.;
            }
            if self.voiced < 3 {
                return None;
            }
            self.active.extend(self.lead.drain(..));
            self.frames = self.voiced;
            return None;
        }
        self.active.extend(samples);
        self.frames += 1;
        if speech {
            self.voiced += 1;
            self.quiet = 0;
        } else {
            self.quiet += 1;
        }
        // Keep more context for brief greetings. Prefer a breath to a hard cut.
        let pauses = if self.captions {
            [13, 10, 9]
        } else {
            [20, 14, 10]
        };
        let pause = match self.frames - self.quiet {
            0..=35 => pauses[0],
            36..=124 => pauses[1],
            _ => pauses[2],
        };

        if self.quiet < pause && self.frames < 300 {
            return None;
        }
        let mut pcm = std::mem::take(&mut self.active);
        pcm.truncate(pcm.len() - self.quiet.saturating_sub(6) * FRAME);
        self.peak = 0.;
        if self.captions {
            boost_quiet(&mut pcm);
        }
        let valid = self.voiced >= if self.captions { 6 } else { 9 };
        self.last_preview = 0;
        self.frames = 0;
        self.voiced = 0;
        self.quiet = 0;
        valid.then_some(pcm)
    }
}

fn boost_quiet(pcm: &mut [i16]) {
    let peak = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    if (1..4096).contains(&peak) {
        let gain = (8192 / i32::from(peak)).min(16);
        for sample in pcm {
            *sample = (i32::from(*sample) * gain) as i16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captions_end_sooner_without_splitting_short_gaps() {
        for (frames, expected) in [(25, 260), (100, 200), (170, 180)] {
            let mut gate = Gate::for_captions();
            for _ in 0..frames {
                assert!(gate.push(&[1200; FRAME]).is_none());
            }
            let delay = (1..=60).find(|_| gate.push(&[0; FRAME]).is_some()).unwrap() * 20;
            assert_eq!(delay, expected);
        }
        let mut gate = Gate::for_captions();
        for (level, frames) in [(1200, 170), (0, 8), (1200, 35)] {
            for _ in 0..frames {
                assert!(gate.push(&[level; FRAME]).is_none());
            }
        }
        assert!((0..10).find_map(|_| gate.push(&[0; FRAME])).unwrap().len() >= 213 * FRAME);
    }

    #[test]
    fn quiet_captions_and_previews_keep_all_samples() {
        let mut g = Gate::for_captions();
        for n in 1..=160 {
            assert!(g.push(&[115; FRAME]).is_none());
            assert_eq!(g.preview().is_some(), matches!(n, 65 | 130));
        }
        let pcm = (0..10).find_map(|_| g.push(&[0; FRAME])).unwrap();
        assert!(pcm[..160 * FRAME].iter().all(|v| *v >= 350));
        assert!(g.preview().is_none());
    }

    #[test]
    fn endpoint_latency() {
        for (frames, expected) in [(25, 400), (100, 280), (170, 200)] {
            let mut gate = Gate::default();
            for _ in 0..frames {
                assert!(gate.push(&[1200; FRAME]).is_none());
            }
            let delay = (1..=60).find(|_| gate.push(&[0; FRAME]).is_some()).unwrap() * 20;
            println!("{} ms input: {} ms endpoint", frames * 20, delay);
            assert_eq!(delay, expected);
        }
    }
    #[test]
    fn rejects_noise_and_joins_brief_gaps() {
        let mut g = Gate::default();
        for (level, n) in [(50, 90), (900, 5), (0, 80), (900, 40), (0, 12), (900, 25)] {
            for _ in 0..n {
                assert!(g.push(&[level; FRAME]).is_none());
            }
        }
        let clip = (0..20).find_map(|_| g.push(&[0; FRAME])).unwrap();
        assert!(clip.len() >= 77 * FRAME);
    }
}
