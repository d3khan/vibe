//! Server-side media handling (plan Section 9): presign lives in api::media;
//! this module verifies uploaded objects before metadata is stored.

use crate::utils::AppError;

/// Probe the first 1 MB of an uploaded object and confirm codec/resolution/fps/watermark.
/// implement with the `mp4` crate (demux boxes) + codec crates (plan Section 9 step 5)
pub async fn verify_upload(
    _r2_key: &str,
    _expected: &serde_json::Value,
) -> Result<serde_json::Value, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}
