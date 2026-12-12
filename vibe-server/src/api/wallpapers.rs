//! Wallpapers (live bg) — plan Sections 5 & 9. Defaults are bundled/seeded; uploads go through
//! client-side normalization first, server-side fallback via crate::transcode.

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::AppError;
use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow)]
pub struct WallpaperRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: Option<String>,
    pub source_url: Option<String>,
    pub normalized_url: String,
    pub thumb_url: Option<String>,
    pub codec: String,
    pub duration_sec: Option<f32>,
    pub loop_count: i32,
    pub is_default: bool,
    pub is_premium: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

async fn defaults(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<Vec<WallpaperRow>>, AppError> {
    let rows = sqlx::query_as::<_, WallpaperRow>(
        "SELECT * FROM wallpapers WHERE is_default = true ORDER BY created_at",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

async fn mine(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Vec<WallpaperRow>>, AppError> {
    let rows = sqlx::query_as::<_, WallpaperRow>(
        "SELECT * FROM wallpapers WHERE user_id = $1 ORDER BY created_at DESC",
    )
    .bind(user.user_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

async fn upload() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

async fn status() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

async fn apply(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    sqlx::query(
        "UPDATE user_settings SET wallpaper_id = $2, updated_at = now() WHERE user_id = $1",
    )
    .bind(user.user_id)
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(axum::http::StatusCode::OK)
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/defaults", get(defaults))
        .route("/mine", get(mine))
        .route("/upload", axum::routing::post(upload))
        .route("/{id}/status", get(status))
        .route("/{id}/apply", axum::routing::post(apply))
}
