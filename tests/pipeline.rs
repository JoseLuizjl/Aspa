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
