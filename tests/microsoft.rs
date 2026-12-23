use aspa::{
    audio::{Mix, render},
    speech::{Synth, Voice},
    stt::Stop,
};
use std::time::Instant;

#[test]
#[ignore = "sends fixed public phrases to Microsoft, without using audio devices"]
fn microsoft_voices() {
    let synth = Synth::new().unwrap();
    let stop = Stop::default();
    let mut failures = Vec::new();
    for (lang, text) in [
        (1, "Good morning. How are you?"),
        (0, "Bom dia. Como vai você?"),
        (2, "Доброе утро. Как дела?"),
    ] {
        let mut previous = None;
        for voice in [Voice::Andrew, Voice::Brian] {
            let now = Instant::now();
            match synth.get(text, lang, voice, &stop) {
                Ok((actual, clip)) => {
                    assert_eq!(actual, voice);
                    let pcm = render(&clip, 48000, Mix::default());
                    assert!(pcm.len() > 12000 && pcm.iter().any(|sample| sample.abs() > 0.01));
                    assert!(pcm.iter().all(|v| v.is_finite()));
                    if let Some(other) = previous.replace(pcm) {
                        assert!(
                            previous.as_ref().unwrap() != &other,
                            "Identical audio for both voices"
                        );
                    }
                    println!(
                        "{voice:?} lang={lang} rate={} samples={} elapsed={:?}",
                        clip.rate,
                        clip.samples.len(),
                        now.elapsed()
                    );
                }
                Err(error) => failures.push(format!(
                    "{voice:?} lang={lang} after {:?}: {error:#}",
                    now.elapsed()
                )),
            }
        }
        if failures.len() == 2 && lang == 1 {
            break;
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
