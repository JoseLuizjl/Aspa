use aspa::{memory::Memory, pipeline::Services, speech::Voice, stt::Stop};
use std::{
    fs,
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[test]
#[ignore = "requires a Portuguese local voice, without playback or network access"]
fn generated_speech_survives_restart() {
    let dir = std::env::temp_dir().join(format!(
        "aspa-voice-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let open = || Services::with_memory(Memory::open(&dir).unwrap()).unwrap();
    let speak = |service: &Services, label: &str| {
        let start = Instant::now();
        let (voice, clip) = service
            .synth
            .get("Você me ouve?", 0, Voice::Local, &Stop::default())
            .unwrap();
        println!("{label} {:?}", start.elapsed());
        assert_eq!(voice, Voice::Local);
        clip
    };
    let first = open();
    let original = speak(&first, "Local synthesis");
    let cached = speak(&first, "RAM");
    assert!(Arc::ptr_eq(&original.samples, &cached.samples));
    assert_eq!(first.memory.hits(), 1);
    first.memory.close();
    assert!(!first.memory.failed());
    drop(first);
    let second = open();
    let restored = speak(&second, "SQLite");
    assert_eq!(second.memory.hits(), 1);
    assert_eq!(restored.rate, original.rate);
    assert_eq!(restored.samples.len(), original.samples.len());
    assert!(
        restored
            .samples
            .iter()
            .zip(original.samples.iter())
            .all(|(a, b)| (a - b.clamp(-1., 1.)).abs() < 0.0001)
    );
    second.memory.close();
    Memory::erase(&dir).unwrap();
    fs::remove_dir(dir).unwrap();
}
