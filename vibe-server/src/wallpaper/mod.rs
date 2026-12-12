//! Wallpaper normalization pipeline helpers (plan Section 9).
//! Client-side normalization is preferred; server fallback lives in crate::transcode.

use crate::db::AppState;
use crate::utils::AppError;
use uuid::Uuid;

/// Insert a pending wallpaper row after upload. `normalized_url` empty => server fallback queue picks it up.
pub async fn insert_pending(
    state: &AppState,
    user_id: Uuid,
    name: Option<String>,
    source_url: String,
    is_premium: bool,
) -> Result<Uuid, AppError> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO wallpapers (id, user_id, name, source_url, normalized_url, codec, is_premium)
         VALUES ($1, $2, $3, $4, '', 'h264', $5)",
    )
    .bind(id)
    .bind(user_id)
    .bind(name)
    .bind(source_url)
    .bind(is_premium)
    .execute(&state.pool)
    .await?;
    Ok(id)
}

/// Thumbnail generation from the first frame.
/// decode first frame (feature video-decode) -> image crate -> webp-rust -> R2 thumb
pub async fn make_thumbnail(_state: &AppState, _wallpaper_id: Uuid) -> Result<String, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}
