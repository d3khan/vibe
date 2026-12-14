//! User settings + app lock + emergency contacts + recovery (plan Section 5, Phase 1).

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::AppError;
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

#[derive(Debug, Deserialize, sqlx::FromRow, serde::Serialize)]
pub struct SettingsRow {
    pub user_id: uuid::Uuid,
    pub theme: String,
    pub accent_color: Option<String>,
    pub font_scale: Option<f32>,
    pub animations_enabled: bool,
    pub sounds_enabled: bool,
    pub wallpaper_id: Option<uuid::Uuid>,
    pub wallpaper_paused: bool,
    pub feed_algorithm: String,
    pub notification_prefs: serde_json::Value,
    pub privacy_prefs: serde_json::Value,
    pub custom_emoji: serde_json::Value,
    pub blocked_users: Vec<uuid::Uuid>,
    pub muted_users: Vec<uuid::Uuid>,
    pub muted_keywords: Vec<String>,
    pub data_saver: bool,
    pub language: String,
}

async fn fetch_settings(
    state: &AppState,
    user_id: uuid::Uuid,
) -> Result<Option<SettingsRow>, AppError> {
    sqlx::query_as::<_, SettingsRow>("SELECT * FROM user_settings WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(AppError::from)
}

async fn get_settings(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<SettingsRow>, AppError> {
    if let Some(r) = fetch_settings(&state, user.user_id).await? {
        return Ok(Json(r));
    }
    sqlx::query("INSERT INTO user_settings (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user.user_id)
        .execute(&state.pool)
        .await?;
    let row = fetch_settings(&state, user.user_id)
        .await?
        .ok_or_else(|| AppError::Internal("settings row missing".into()))?;
    Ok(Json(row))
}

#[derive(Debug, Deserialize)]
pub struct PatchSettings {
    theme: Option<String>,
    accent_color: Option<String>,
    font_scale: Option<f32>,
    animations_enabled: Option<bool>,
    sounds_enabled: Option<bool>,
    wallpaper_paused: Option<bool>,
    feed_algorithm: Option<String>,
    notification_prefs: Option<serde_json::Value>,
    privacy_prefs: Option<serde_json::Value>,
    data_saver: Option<bool>,
    language: Option<String>,
}

async fn patch_settings(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<PatchSettings>,
) -> Result<Json<SettingsRow>, AppError> {
    if let Some(t) = &body.theme {
        if !["light", "dark", "system"].contains(&t.as_str()) {
            return Err(AppError::BadRequest(
                "theme must be one of: light, dark, system".into(),
            ));
        }
    }
    sqlx::query(
        "UPDATE user_settings SET
           theme = COALESCE($2, theme), accent_color = COALESCE($3, accent_color),
           font_scale = COALESCE($4, font_scale), animations_enabled = COALESCE($5, animations_enabled),
           sounds_enabled = COALESCE($6, sounds_enabled), wallpaper_paused = COALESCE($7, wallpaper_paused),
           feed_algorithm = COALESCE($8, feed_algorithm), notification_prefs = COALESCE($9, notification_prefs),
           privacy_prefs = COALESCE($10, privacy_prefs), data_saver = COALESCE($11, data_saver),
           language = COALESCE($12, language), updated_at = now()
         WHERE user_id = $1",
    )
    .bind(user.user_id)
    .bind(body.theme)
    .bind(body.accent_color)
    .bind(body.font_scale)
    .bind(body.animations_enabled)
    .bind(body.sounds_enabled)
    .bind(body.wallpaper_paused)
    .bind(body.feed_algorithm)
    .bind(body.notification_prefs)
    .bind(body.privacy_prefs)
    .bind(body.data_saver)
    .bind(body.language)
    .execute(&state.pool)
    .await?;
    get_settings(State(state), user).await
}

#[derive(Debug, Deserialize)]
pub struct AppLockBody {
    enabled: bool,
    pin: Option<String>,
    biometric: Option<bool>,
}

async fn app_lock(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<AppLockBody>,
) -> Result<axum::http::StatusCode, AppError> {
    let hash = match &body.pin {
        Some(pin) if body.enabled => Some(
            vibe_core::crypto::hash_password(pin).map_err(|e| AppError::Internal(e.to_string()))?,
        ),
        _ => None,
    };
    sqlx::query(
        "UPDATE users SET app_lock_enabled = $2, app_lock_hash = COALESCE($3, app_lock_hash),
           biometric_enabled = COALESCE($4, biometric_enabled), updated_at = now() WHERE id = $1",
    )
    .bind(user.user_id)
    .bind(body.enabled)
    .bind(hash)
    .bind(body.biometric)
    .execute(&state.pool)
    .await?;
    Ok(axum::http::StatusCode::OK)
}

#[derive(Debug, Deserialize)]
pub struct EmergencyContactsBody {
    contact_1_id: Option<uuid::Uuid>,
    contact_2_id: Option<uuid::Uuid>,
}

async fn emergency_contacts(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<EmergencyContactsBody>,
) -> Result<axum::http::StatusCode, AppError> {
    sqlx::query("UPDATE users SET emergency_contact_1 = $2, emergency_contact_2 = $3, updated_at = now() WHERE id = $1")
        .bind(user.user_id)
        .bind(body.contact_1_id)
        .bind(body.contact_2_id)
        .execute(&state.pool)
        .await?;
    Ok(axum::http::StatusCode::OK)
}

async fn recovery_initiate() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

async fn recovery_verify() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(get_settings).patch(patch_settings))
        .route("/app-lock", post(app_lock))
        .route("/emergency-contacts", post(emergency_contacts))
        .route("/recovery/initiate", post(recovery_initiate))
        .route("/recovery/verify", post(recovery_verify))
}
