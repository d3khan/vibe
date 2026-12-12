//! Webhooks (plan Section 5): Stripe signature verification + FCM receipts.

use crate::db::AppState;
use crate::utils::AppError;
use axum::extract::{Request, State};
use axum::routing::post;
use axum::Router;
use hmac::{Hmac, Mac};
use sha2::Sha256;

async fn stripe(
    State(state): State<AppState>,
    req: Request,
) -> Result<axum::http::StatusCode, AppError> {
    let headers = req.headers().clone();
    let body = axum::body::to_bytes(req.into_body(), 10 * 1024 * 1024)
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let sig = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::BadRequest("missing stripe-signature".into()))?;
    // Stripe sig: t=...,v1=...
    let v1 = sig
        .split(',')
        .find_map(|kv| kv.trim().strip_prefix("v1="))
        .ok_or_else(|| AppError::BadRequest("bad signature header".into()))?;
    let t = sig
        .split(',')
        .find_map(|kv| kv.trim().strip_prefix("t="))
        .unwrap_or("0");
    let mut mac = Hmac::<Sha256>::new_from_slice(state.config.stripe_webhook_secret.as_bytes())
        .map_err(|e| AppError::Internal(e.to_string()))?;
    mac.update(format!("{}.", t).as_bytes());
    mac.update(&body);
    let expected = hex::encode(mac.finalize().into_bytes());
    if expected != v1 {
        return Err(AppError::Unauthorized("bad stripe signature".into()));
    }
    // Phase 4: dispatch event types — checkout.session.completed -> entitlements (crate::premium),
    // customer.subscription.updated/deleted -> status updates
    tracing::info!(event = %String::from_utf8_lossy(&body), "stripe webhook received");
    Ok(axum::http::StatusCode::OK)
}

async fn fcm(_state: State<AppState>, _req: Request) -> Result<axum::http::StatusCode, AppError> {
    // FCM delivery receipts -> mark push_queue rows
    Ok(axum::http::StatusCode::OK)
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/stripe", post(stripe))
        .route("/fcm", post(fcm))
}
