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
}
impl Gate {
    pub fn push(&mut self, samples: &[i16; FRAME]) -> Option<Vec<i16>> {
        let talking = !self.active.is_empty();
        let power = samples.iter().map(|&s| (s as f32).powi(2)).sum::<f32>() / FRAME as f32;
        let threshold = if talking {
            132f32.max(self.noise * 1.8)
        } else {
            262f32.max(self.noise * 3.2)
        };
        let speech = power >= threshold * threshold;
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
        let pause = match self.frames - self.quiet {
            0..=35 => 20,
            36..=124 => 14,
            _ => 10,
        };
        if self.quiet < pause && self.frames < 300 {
            return None;
        }
        let mut pcm = std::mem::take(&mut self.active);
        pcm.truncate(pcm.len() - self.quiet.saturating_sub(6) * FRAME);
        let valid = self.voiced >= 9;
        self.frames = 0;
        self.voiced = 0;
        self.quiet = 0;
        valid.then_some(pcm)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
