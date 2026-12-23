use aspa::{
    audio::Mix,
    pipeline::{Job, Mode, Services, Update},
    speech::Voice,
    stt::{Decoder, Stop},
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

#[test]
fn preview_does_not_require_audio_devices() {
    let session = Job {
        mode: Mode::Translate,
        from: 0,
        to: 1,
        voice: Voice::Local,
        mix: Mix::default(),
        input: None,
        output: None,
        text: "Você me ouve?".to_owned(),
        services: Arc::new(Services::new().unwrap()),
    }
    .start();
    assert!(
        matches!(session.rx.recv_timeout(Duration::from_secs(3)).unwrap(),Update::Translated(_,text,_) if text=="Can you hear me?")
    );
    assert!(matches!(
        session.rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        Update::Done(Ok(()))
    ));
}
#[test]
fn cancellation_prevents_synthesis() {
    let service = Services::new().unwrap();
    let stop = Stop::default();
    stop.cancel();
    assert!(service.synth.get("Hello", 1, Voice::Auto, &stop).is_err());
}
#[test]
#[ignore = "requires an installed Portuguese local voice and the recognition runtime"]
fn local_roundtrip() {
    let service = Services::new().unwrap();
    let stop = Stop::default();
    let start = Instant::now();
    let text = "Bom dia, como vai você?";
    let (_, clip) = service.synth.get(text, 0, Voice::Local, &stop).unwrap();
    println!("{} {:?}", aspa::speech::LOCAL_NAME, start.elapsed());
    assert!((8000..=48000).contains(&clip.rate));
    let start = Instant::now();
    let (_, cached) = service.synth.get(text, 0, Voice::Local, &stop).unwrap();
    assert!(Arc::ptr_eq(&clip.samples, &cached.samples));
    println!("Cached {:?}", start.elapsed());
    let pcm = aspa::audio::render(&clip, 16000, Mix::default())
        .iter()
        .map(|s| (s * 32767.) as i16)
        .collect::<Vec<_>>();
    for n in [1, 2, 4] {
        let mut decoder = Decoder::open(n).unwrap();
        let mut warm = vec![];
        for i in 0..6 {
            let start = Instant::now();
            let result = decoder.decode(&pcm, 0, &stop).unwrap();
            let ms = start.elapsed().as_millis();
            println!("{n} threads #{i}: {ms} ms {result}");
            assert!(!result.is_empty());
            if i != 0 {
                warm.push(ms);
            }
        }
        warm.sort();
        println!("{n} threads warm median {} ms", warm[2]);
    }
}

#[test]
#[ignore = "requires a local audio output"]
fn silent_playback() {
    use aspa::audio::{Clip, Player, devices};
    let outputs = devices(false).unwrap();
    let stop = Stop::default();
    let player = Player::new(&outputs[0].1, stop.clone()).unwrap();
    let silence = Clip {
        rate: 16000,
        samples: vec![0.; 3200].into(),
    };
    player.play(&silence, Mix::default(), &stop).unwrap();
    stop.cancel();
    assert!(player.play(&silence, Mix::default(), &stop).is_err());
}

#[test]
#[ignore = "requires a local English voice and the recognition engine"]
fn caption_timing() {
    use aspa::gate::{FRAME, Gate};
    let service = Services::new().unwrap();
    let stop = Stop::default();
    let mut decoder = Decoder::open(2).unwrap();
    for (text, peak) in [
        ("Can you hear me?", 12000),
        ("Can you hear me?", 12000),
        ("Can you hear me?", 720),
        ("Yes.", 12000),
        (
            "We need to leave before the rain starts. Please remember to bring your coat.",
            12000,
        ),
        (
            "I think we should take a look at the next example because it explains how everything works together.",
            12000,
        ),
    ] {
        let (_, clip) = service.synth.get(text, 1, Voice::Local, &stop).unwrap();
        let pcm = aspa::audio::render(&clip, 16000, Mix::default());
        let max = pcm.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
        let mut gate = Gate::for_captions();
        let mut result = Vec::new();
        let mut audio: Vec<i16> = pcm.iter().map(|s| (s / max * peak as f32) as i16).collect();
        audio.resize(audio.len() + 16000, 0);
        for (i, chunk) in audio.as_chunks::<FRAME>().0.iter().enumerate() {
            if let Some(samples) = gate.push(chunk) {
                let start = Instant::now();
                let words = decoder.decode(&samples, 1, &stop).unwrap();
                result.push(((i + 1) * 20, start.elapsed().as_millis(), words));
            } else if let Some(preview) = gate.preview() {
                let start = Instant::now();
                let words = decoder.decode(&preview, 1, &stop).unwrap();
                println!(
                    "preview at {}ms + {}ms {words}",
                    (i + 1) * 20,
                    start.elapsed().as_millis()
                );
            }
        }
        assert!(
            result.iter().any(|(_, _, s)| !s.is_empty()),
            "No caption for {text}"
        );
        println!("peak={peak} {text} {result:?}");
    }
}
