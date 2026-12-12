//! Live streaming (plan Section 8, Phase 3): ingest -> SFU fanout -> HLS recording to R2 for replay.
//! oxpulse-sfu-kit one-publisher/many-viewer mode + HLS segmenter writing to R2.

use crate::db::AppState;
use crate::utils::AppError;

pub async fn start_stream(
    _state: &AppState,
    _host_id: uuid::Uuid,
    _title: &str,
) -> Result<serde_json::Value, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub async fn end_stream(_state: &AppState, _stream_id: uuid::Uuid) -> Result<(), AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}
