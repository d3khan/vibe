//! Live streams (plan Section 5, Phase 3): ingest via SFU (oxpulse-sfu-kit), HLS replay to R2.

use crate::db::AppState;
use crate::utils::AppError;
use axum::routing::{get, post};
use axum::Router;

macro_rules! stub {
    ($name:ident, $todo:expr) => {
        async fn $name() -> Result<axum::http::StatusCode, AppError> {
            Err(AppError::NotImplemented($todo.into()))
        }
    };
}

stub!(start_live, "not implemented yet");
stub!(end_live, "not implemented yet");
stub!(get_live, "not implemented yet");

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/start", post(start_live))
        .route("/end", post(end_live))
        .route("/{id}", get(get_live))
    // viewer signaling: WS /api/v1/live/{id}/watch handled in crate::ws
}
