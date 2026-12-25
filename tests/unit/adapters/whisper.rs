use super::*;

/// `XAT_WHISPER_AUDIO=voice.ogg cargo test -- --ignored --nocapture writes_down`
#[test]
#[ignore = "downloads the model and needs an audio"]
fn writes_down_an_audio() {
    let audio = std::env::var("XAT_WHISPER_AUDIO").unwrap();
    let start = std::time::Instant::now();
    let text = transcriber().unwrap().transcribe(&audio, &|_| {}).unwrap();
    println!("{:.1} s: {text}", start.elapsed().as_secs_f32());
    assert!(!text.is_empty());
}
