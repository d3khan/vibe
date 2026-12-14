//! Media presign + upload verification (plan Section 9).
//! Flow: client normalizes locally -> POST /presign -> direct PUT to R2 -> server verifies first bytes.

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::AppError;
use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use object_store::path::Path;
use object_store::signer::Signer;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct PresignBody {
    pub key: String, // e.g. "posts/<uuid>.mp4"
    pub op: String,  // "put" | "get"
    pub content_type: Option<String>,
}

async fn presign(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(body): Json<PresignBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let key = body.key.trim_start_matches('/');
    if key.is_empty()
        || key.len() > 512
        || key.contains("..")
        || key.contains('\\')
        || key.starts_with('/')
    {
        return Err(AppError::BadRequest(
            "invalid key: must be a relative path without '..'".into(),
        ));
    }
    let path = Path::from(key);
    let ttl = std::time::Duration::from_secs(state.config.r2_presign_ttl_secs);
    let signed = match body.op.as_str() {
        "put" => state
            .r2
            .signed_url(reqwest::Method::PUT, &path, ttl)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?,
        _ => state
            .r2
            .signed_url(reqwest::Method::GET, &path, ttl)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?,
    };
    let url = signed.to_string();
    Ok(Json(
        serde_json::json!({ "url": url, "key": path.to_string(), "ttl_secs": state.config.r2_presign_ttl_secs }),
    ))
}

async fn verify() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/presign", post(presign))
        .route("/verify", post(verify))
}
