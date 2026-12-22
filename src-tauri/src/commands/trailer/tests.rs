use super::*;

/// One second of 440 Hz, stereo, in AAC and in fragments like Steam's:
/// ffmpeg -f lavfi -i sine=frequency=440:sample_rate=48000:duration=1 -ac 2 -c:a aac -b:a 32k
///   -movflags frag_keyframe+empty_moov+default_base_moof -frag_duration 500000 tone.mp4
const TONE: &[u8] = include_bytes!("tone.mp4");

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

#[test]
fn decodes_every_fragment_to_wav() {
    let wav = decode(TONE.to_vec()).unwrap();
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 2);
    assert_eq!(u32_at(&wav, 24), 48000);
    assert_eq!(u32_at(&wav, 40) as usize, wav.len() - 44);
    assert_eq!(u32_at(&wav, 4) as usize, wav.len() - 8);
    let seconds = (wav.len() - 44) as f64 / 4.0 / 48000.0;
    assert!((0.95..1.1).contains(&seconds), "{seconds}");

    // The tone itself: 440 times up through zero in that second.
    let left: Vec<i16> = wav[44..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|frame| i16::from_le_bytes([frame[0], frame[1]]))
        .collect();
    let rises = left.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
    assert!((425..=455).contains(&rises), "{rises}");
}

#[test]
fn what_is_no_sound_is_an_error() {
    assert!(decode(b"<html>not found</html>".to_vec()).is_err());
    assert!(decode(Vec::new()).is_err());
}

#[test]
fn only_steams_servers_are_asked() {
    assert!(is_steam_video("https://video.akamai.steamstatic.com/a.m4s"));
    for url in [
        "http://video.akamai.steamstatic.com/a.m4s",
        "https://steamstatic.com.evil.example/a.m4s",
        "https://evilsteamstatic.com/a.m4s",
        "https://user@127.0.0.1/.steamstatic.com",
        "file:///etc/passwd",
        "",
    ] {
        assert!(!is_steam_video(url), "{url}");
    }
}

/// A server on this machine that answers one request with these bytes.
fn answer_once(answer: Vec<u8>) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/a.m4s", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0; 4096]);
        // The client may hang up once it has enough.
        let _ = stream.write_all(&answer);
    });
    url
}

#[test]
fn a_piece_that_doesnt_say_how_large_it_is_is_limited_too() {
    let piece = |length: usize| {
        let mut answer = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec();
        answer.resize(answer.len() + length, 0);
        tauri::async_runtime::block_on(fetch(answer_once(answer)))
    };
    assert_eq!(piece(1000).unwrap().len(), 1000);
    assert!(piece(MAX_SEGMENT_BYTES + 1).is_err());
}
