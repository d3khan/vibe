//! Voice notes (plan Section 3/7): cpal capture -> 16-bit PCM -> WAV (pure Rust).
//! Feature `audio`. The plan names rusty_flac; no pure-Rust FLAC encoder exists
//! on crates.io, so the spike uses WAV (universally decodable) — swap the
//! container when a FLAC encoder lands.

use super::MediaError;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

/// Wrap 16-bit little-endian PCM in a canonical WAV header.
pub fn encode_wav(pcm_le_i16: &[u8], sample_rate: u32, channels: u16) -> Vec<u8> {
    let data_len = pcm_le_i16.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm_le_i16.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * channels as u32 * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&(channels * 2).to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm_le_i16);
    out
}

/// cpal::Stream is `!Send` on Windows, but the recorder is only ever touched from
/// the Slint UI thread, so the stream is stored behind a raw pointer.
pub struct VoiceRecorder {
    buffer: Arc<Mutex<Vec<i16>>>,
    stream: *mut cpal::Stream,
    sample_rate: u32,
}

unsafe impl Send for VoiceRecorder {}

impl Default for VoiceRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceRecorder {
    pub fn new() -> Self {
        Self {
            buffer: Arc::new(Mutex::new(Vec::new())),
            stream: std::ptr::null_mut(),
            sample_rate: 48000,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Start capturing from the default input device. Returns Err if no mic.
    pub fn start(&mut self) -> Result<(), MediaError> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| MediaError::Other("no microphone available".into()))?;
        let config = device
            .default_input_config()
            .map_err(|e| MediaError::Other(e.to_string()))?;
        self.sample_rate = config.sample_rate().0;
        let buffer = Arc::clone(&self.buffer);
        let err_fn = |e: cpal::StreamError| tracing::warn!(%e, "capture error");
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &config.config(),
                move |data: &[f32], _| {
                    let mut b = buffer.lock().unwrap();
                    b.extend(
                        data.iter()
                            .map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16),
                    );
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                &config.config(),
                move |data: &[i16], _| {
                    buffer.lock().unwrap().extend_from_slice(data);
                },
                err_fn,
                None,
            ),
            other => {
                return Err(MediaError::Other(format!(
                    "unsupported sample format {other:?}"
                )))
            }
        }
        .map_err(|e| MediaError::Other(e.to_string()))?;
        stream
            .play()
            .map_err(|e| MediaError::Other(e.to_string()))?;
        self.buffer.lock().unwrap().clear();
        self.stream = Box::into_raw(Box::new(stream));
        Ok(())
    }

    /// Stop and return WAV bytes of everything captured.
    pub fn stop(&mut self) -> Result<Vec<u8>, MediaError> {
        drop(unsafe { Box::from_raw(self.stream) });
        self.stream = std::ptr::null_mut();
        let samples = self.buffer.lock().unwrap().clone();
        let mut pcm = Vec::with_capacity(samples.len() * 2);
        for s in samples {
            pcm.extend_from_slice(&s.to_le_bytes());
        }
        Ok(encode_wav(&pcm, self.sample_rate, 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_is_canonical() {
        let pcm = vec![0u8; 320]; // 160 samples of silence
        let wav = encode_wav(&pcm, 16000, 1);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 36 + 320);
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes(wav[24..26].try_into().unwrap()), 16000);
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(wav.len(), 44 + 320);
    }
}
