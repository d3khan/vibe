//! Stories / status (24h ephemeral) — plan Section 5, Phase 2.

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

stub!(create_story, "not implemented yet");
stub!(story_tray, "not implemented yet");
stub!(get_story, "not implemented yet");
stub!(delete_story, "not implemented yet");

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", post(create_story))
        .route("/tray", get(story_tray))
        .route("/{id}", get(get_story).delete(delete_story))
}
