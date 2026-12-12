//! vibe-platform: one trait per OS service, one impl per target (plan Section 7).
//! vibe-desktop / vibe-android / vibe-web provide the concrete `Platform`.

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("not supported on this platform: {0}")]
    Unsupported(&'static str),
    #[error("platform error: {0}")]
    Other(String),
}

/// Push notifications. Android = FCM via the ~100-line Kotlin shim (the one accepted
/// non-Rust exception, plan Section 1); Windows = WNS; web = Web Push.
pub trait Notifications {
    fn register_token(&mut self, token: String) -> Result<(), PlatformError>;
    fn on_message(
        &mut self,
        f: Box<dyn FnMut(serde_json::Value) + Send>,
    ) -> Result<(), PlatformError>;
}

/// Biometric unlock (Android BiometricPrompt, Windows Hello). Linux: none.
pub trait Biometric {
    fn is_available(&self) -> bool;
    fn prompt(&mut self, reason: &str) -> Result<bool, PlatformError>;
}

/// Screen capture for screen share: MediaProjection (Android), DXGI/WGC (Windows),
/// PipeWire + xdg-desktop-portal (Linux — plan risk register).
pub trait ScreenCapture {
    fn start_capture(&mut self) -> Result<(), PlatformError>;
    fn stop_capture(&mut self) -> Result<(), PlatformError>;
}

/// Audio: cpal capture/playback configuration per platform.
pub trait Audio {
    fn default_input_device(&self) -> Option<String>;
    fn default_output_device(&self) -> Option<String>;
}

/// Sandboxed filesystem paths (Android scoped storage).
pub trait Fs {
    fn cache_dir(&self) -> std::path::PathBuf;
    fn media_dir(&self) -> std::path::PathBuf;
    fn keys_dir(&self) -> std::path::PathBuf; // secure-enclave-backed key storage
}

pub trait Clipboard {
    fn set_text(&mut self, text: &str) -> Result<(), PlatformError>;
    fn get_text(&mut self) -> Result<String, PlatformError>;
}

/// Aggregate handle handed to the UI layer.
pub struct Platform {
    pub fs: Box<dyn Fs + Send>,
    pub clipboard: Box<dyn Clipboard + Send>,
    // add notifications/biometric/capture/audio impls per target
}
