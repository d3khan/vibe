//! Calls REST (plan Section 5): TURN credentials now; actual signaling flows over /api/v1/ws (crate::ws).

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::AppError;
use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use hmac::{Hmac, Mac};
use sha2::Sha256;

/// Time-limited TURN REST credentials (RFC 7065-ish, what coturn/webrtc-turn accept).
async fn turn_credentials(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<serde_json::Value>, AppError> {
    let ttl_secs: u64 = 3600;
    let now = chrono::Utc::now().timestamp() as u64;
    let username = format!("{}:vibe", now + ttl_secs);
    let mut mac = Hmac::<Sha256>::new_from_slice(state.config.turn_shared_secret.as_bytes())
        .map_err(|e| AppError::Internal(e.to_string()))?;
    mac.update(username.as_bytes());
    let password = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        mac.finalize().into_bytes(),
    );
    Ok(Json(serde_json::json!({
        "username": username,
        "password": password,
        "ttl_secs": ttl_secs,
        "urls": [
            format!("turn:{}:3478?transport=udp", state.config.turn_public_ip),
            format!("turn:{}:3478?transport=tcp", state.config.turn_public_ip),
            format!("turns:{}:5349?transport=tcp", state.config.turn_public_ip),
        ],
        "realm": state.config.turn_realm,
    })))
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/turn-credentials", get(turn_credentials))
}
