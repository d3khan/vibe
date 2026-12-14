//! Media pipeline interfaces (plan Section 9): decode, normalize, wallpaper player, voice notes.
//!
//! Submodules:
//! - `wallpaper`: live wallpaper render path (frame ring -> RGBA texture-ready buffer). Spike 1.
//! - `upload`: client-side video probe/normalize + presigned upload to Neon Object Storage. Spike 3.
//! - `audio` (feature `audio`): cpal capture + WAV encode for voice notes.

#[cfg(feature = "audio")]
pub mod audio;
pub mod upload;
pub mod wallpaper;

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

/// Live wallpaper player: feeds decoded frames as a texture behind the UI.
pub trait WallpaperPlayer {
    fn load(&mut self, normalized_mp4: &[u8]) -> Result<(), MediaError>;
    fn play(&mut self);
    fn pause(&mut self);
    /// Called by AppLifecycle / battery listener to auto-pause (plan Section 9 battery safeguards).
    fn set_auto_pause_on_hidden(&mut self, enabled: bool);
}

pub use upload::{
    apply_watermark, normalize_for_upload, plan_normalize, probe_mp4, upload_video, VideoInfo,
};
pub use wallpaper::{yuv420_to_rgba, FrameRing, RgbaFrame, WallpaperRenderer};
