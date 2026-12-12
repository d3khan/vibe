//! Feed posts: create/like/comment/share (plan Section 5, Phase 2).

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::AppError;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

macro_rules! stub {
    ($name:ident, $todo:expr) => {
        async fn $name() -> Result<axum::http::StatusCode, AppError> {
            Err(AppError::NotImplemented($todo.into()))
        }
    };
}

stub!(create_post, "not implemented yet");
stub!(get_post, "not implemented yet");
stub!(delete_post, "not implemented yet");
stub!(like, "not implemented yet");
stub!(unlike, "not implemented yet");
stub!(comment, "not implemented yet");
stub!(list_comments, "not implemented yet");
stub!(share, "not implemented yet");

async fn _unused(
    _: State<AppState>,
    _: AuthUser,
    _: Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    Err(AppError::NotImplemented("see stubs".into()))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", post(create_post))
        .route("/{id}", get(get_post).delete(delete_post))
        .route("/{id}/like", post(like).delete(unlike))
        .route("/{id}/comments", post(comment).get(list_comments))
        .route("/{id}/share", post(share))
}
