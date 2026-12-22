//! The sound of a game's trailer, decoded for the window.
//!
//! Steam's trailers are AV1 video, which the window plays itself, with AAC
//! sound, which it can't: the Chromium Laufzeit ships has no licensed codecs.
//! So the sound is fetched and decoded here and handed over as a WAV file,
//! which the page plays along with the video (`lib/trailer.ts`).

use std::io::Cursor;
use std::time::Duration;

use futures_util::stream::{self, StreamExt, TryStreamExt};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::TrackType;
use symphonia::core::io::MediaSourceStream;

use crate::error::AppError;

/// Ten minutes in Steam's pieces of three seconds; the whole sound is kept
/// in memory, and no trailer is longer.
const MAX_SEGMENTS: usize = 200;
const MAX_SEGMENT_BYTES: usize = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

/// Only Steam's own servers: the addresses come from the window.
fn is_steam_video(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|url| {
        url.scheme() == "https"
            && url
                .host_str()
                .is_some_and(|host| host.ends_with(".steamstatic.com"))
    })
}

async fn fetch(url: String) -> Result<Vec<u8>, String> {
    let error = |e: reqwest::Error| format!("Could not load the trailer's sound: {e}");
    let mut response = crate::http::client()
        .get(&url)
        .timeout(TIMEOUT)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(error)?;
    // Counted as it comes: an answer needn't say how long it is.
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(error)? {
        if bytes.len() + chunk.len() > MAX_SEGMENT_BYTES {
            return Err("The trailer's sound is too large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// An MP4 file's sound as 16-bit WAV.
fn decode(mp4: Vec<u8>) -> Result<Vec<u8>, String> {
    let error = |e: SymphoniaError| format!("Could not decode the trailer's sound: {e}");
    let source = MediaSourceStream::new(Box::new(Cursor::new(mp4)), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(
            &Default::default(),
            source,
            Default::default(),
            Default::default(),
        )
        .map_err(error)?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("The trailer has no sound")?;
    let track_id = track.id;
    let params = track.codec_params.as_ref().and_then(|p| p.audio());
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(
            params.ok_or("The trailer has no sound")?,
            &AudioDecoderOptions::default(),
        )
        .map_err(error)?;

    let mut samples: Vec<i16> = Vec::new();
    let mut shape: Option<(u32, u16)> = None;
    let mut piece: Vec<i16> = Vec::new();
    while let Some(packet) = format.next_packet().map_err(error)? {
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(audio) => {
                shape.get_or_insert((
                    audio.spec().rate(),
                    u16::try_from(audio.spec().channels().count()).unwrap_or(2),
                ));
                piece.resize(audio.samples_interleaved(), 0);
                audio.copy_to_slice_interleaved(&mut piece);
                samples.extend_from_slice(&piece);
            }
            // A broken packet is a short gap, not the end.
            Err(SymphoniaError::DecodeError(_)) => {}
            Err(e) => return Err(error(e)),
        }
    }
    let (rate, channels) = shape.ok_or("The trailer has no sound")?;
    Ok(wav(&samples, rate, channels))
}

fn wav(samples: &[i16], rate: u32, channels: u16) -> Vec<u8> {
    let data_len = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX - 36);
    let frame = channels * 2;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(frame)).to_le_bytes());
    out.extend_from_slice(&frame.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    out
}

/// The sound of the trailer in these pieces (the first one says how to read
/// the others), as a WAV file.
#[tauri::command]
pub async fn get_trailer_sound(segments: Vec<String>) -> Result<tauri::ipc::Response, AppError> {
    if segments.len() > MAX_SEGMENTS || !segments.iter().all(|url| is_steam_video(url)) {
        return Err("Not a trailer from Steam".to_string().into());
    }
    let pieces: Vec<Vec<u8>> = stream::iter(segments.into_iter().map(fetch))
        .buffered(6)
        .try_collect()
        .await?;
    let sound = tauri::async_runtime::spawn_blocking(move || decode(pieces.concat()))
        .await
        .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(sound))
}

#[cfg(test)]
mod tests;
