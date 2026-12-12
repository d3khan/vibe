//! Media pipeline interfaces (plan Section 9): decode, normalize, wallpaper player.
//!
//! Real codec crates (rust_h264 / rust_h265 / rav1d / rusty_h264 / rav1e / containr) are heavy;
//! they live behind cargo features so host `cargo check` stays fast.
//! enable features `video-decode`, `video-encode`, `audio` per platform target.

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("codec feature not enabled for this target ()")]
    FeatureDisabled,
    #[error("media error: {0}")]
    Other(String),
}

/// Demux + decode any supported container (mp4/mkv/webm) into frames.
pub trait Demuxer {
    fn open(&mut self, bytes: &[u8]) -> Result<(), MediaError>;
    fn next_frame(&mut self) -> Result<Option<Frame>, MediaError>;
}

pub struct Frame {
    pub pts: u64,
    pub width: u32,
    pub height: u32,
    /// YUV420 planar data (Y, then U, then V planes).
    pub yuv: Vec<u8>,
}

/// Client-side normalization at upload (plan Section 9): downscale to 720p30, watermark, encode H.264.
pub fn normalize_for_upload(_input: &[u8]) -> Result<Vec<u8>, MediaError> {
    // demux (containr) -> decode (rust_h264/rust_h265/rav1d) -> downscale ->
    // burn watermark -> encode (rusty_h264 / rav1e) -> mux mp4
    Err(MediaError::FeatureDisabled)
}

/// Live wallpaper player: feeds decoded frames as a texture behind the UI.
pub trait WallpaperPlayer {
    fn load(&mut self, normalized_mp4: &[u8]) -> Result<(), MediaError>;
    fn play(&mut self);
    fn pause(&mut self);
    /// Called by AppLifecycle / battery listener to auto-pause (plan Section 9 battery safeguards).
    fn set_auto_pause_on_hidden(&mut self, enabled: bool);
}

/// Voice note: cpal capture -> rusty_flac encode (plan Section 3).
pub fn encode_voice_note(_pcm: &[u8]) -> Result<Vec<u8>, MediaError> {
    // cpal input stream -> rusty_flac encode -> FLAC bytes (feature `audio`)
    Err(MediaError::FeatureDisabled)
}
