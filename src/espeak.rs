use crate::{audio::Clip, issue::Issue};
use anyhow::{Context, Result, ensure};
use std::{
    io::Write,
    process::{Command, Stdio},
};

pub fn speak(text: &str, lang: usize) -> Result<Clip> {
    let voice = ["pt-br", "en-us", "ru"]
        .get(lang)
        .context(Issue::LocalVoice)?;
    let mut child = Command::new("espeak-ng")
        .args(["--stdin", "--stdout", "-v", voice])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context(Issue::LocalVoice)?;
    let sent = child
        .stdin
        .take()
        .context(Issue::LocalSpeech)?
        .write_all(text.as_bytes());
    let result = child.wait_with_output()?;
    sent?;
    ensure!(result.status.success(), Issue::LocalSpeech);
    decode(&result.stdout)
}

fn decode(wav: &[u8]) -> Result<Clip> {
    // eSpeak streams a mono PCM WAV with a placeholder data length on stdout.
    ensure!(
        wav.len() > 44
            && &wav[..4] == b"RIFF"
            && &wav[8..16] == b"WAVEfmt "
            && wav[20..24] == [1, 0, 1, 0]
            && wav[34..36] == [16, 0]
            && &wav[36..40] == b"data"
            && wav.len().is_multiple_of(2),
        Issue::LocalSpeech
    );
    let rate = u32::from_le_bytes(wav[24..28].try_into()?);
    ensure!((8000..=48000).contains(&rate), Issue::LocalSpeech);
    let samples = wav[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|s| i16::from_le_bytes(*s) as f32 / 32768.)
        .collect();
    Ok(Clip { rate, samples })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_incomplete_wav() {
        assert!(decode(b"RIFF").is_err());
        assert!(decode(&[0; 48]).is_err());
    }
    #[test]
    #[ignore = "requires eSpeak NG"]
    fn local_voices() {
        for (lang, text) in ["Bom dia", "Good morning", "Доброе утро"]
            .iter()
            .enumerate()
        {
            let clip = speak(text, lang).unwrap();
            assert!(clip.samples.iter().any(|v| v.abs() > 0.01));
        }
    }
}
