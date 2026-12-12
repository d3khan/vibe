//! Premium / payments (plan Section 5, Phase 4): plans live; Stripe checkout handled in crate::premium.

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::AppError;
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

async fn plans(State(state): State<AppState>) -> Result<Json<serde_json::Value>, AppError> {
    Ok(Json(serde_json::json!([
        { "id": "monthly", "tier": "monthly", "price_id": state.config.stripe_price_monthly },
        { "id": "yearly", "tier": "yearly", "price_id": state.config.stripe_price_yearly },
        { "id": "lifetime", "tier": "lifetime", "price_id": null }
    ])))
}

async fn checkout() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

async fn gift() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

#[derive(Debug, Deserialize)]
pub struct RedeemBody {
    code: String,
}

async fn redeem(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<RedeemBody>,
) -> Result<axum::http::StatusCode, AppError> {
    let row = sqlx::query_as::<_, (uuid::Uuid, String, Option<i32>)>(
        "SELECT id, tier, duration_days FROM gift_cards WHERE redeemed_at IS NULL AND (expires_at IS NULL OR expires_at > now())",
    )
    .fetch_all(&state.pool)
    .await?;
    for (id, tier, duration_days) in row {
        // code_hash is argon2; verify against the plaintext code
        let hash: Option<String> =
            sqlx::query_scalar("SELECT code_hash FROM gift_cards WHERE id = $1")
                .bind(id)
                .fetch_optional(&state.pool)
                .await?
                .flatten();
        if let Some(hash) = hash {
            if vibe_core::crypto::verify_password(&body.code, &hash).unwrap_or(false) {
                let days = duration_days.unwrap_or(30) as i64;
                sqlx::query(
                    "UPDATE gift_cards SET redeemed_by = $2, redeemed_at = now() WHERE id = $1;
                     UPDATE users SET is_premium = true, premium_expires = now() + ($3 || ' days')::interval WHERE id = $2",
                )
                .bind(id)
                .bind(user.user_id)
                .bind(days)
                .execute(&state.pool)
                .await?;
                let _ = tier;
                return Ok(axum::http::StatusCode::OK);
            }
        }
    }
    Err(AppError::BadRequest(
        "invalid or already-redeemed code".into(),
    ))
}

async fn status(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<serde_json::Value>, AppError> {
    let row = sqlx::query_as::<_, (bool, Option<chrono::DateTime<chrono::Utc>>)>(
        "SELECT is_premium, premium_expires FROM users WHERE id = $1",
    )
    .bind(user.user_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(serde_json::json!({
        "is_premium": row.0 && row.1.map(|e| e > chrono::Utc::now()).unwrap_or(row.0),
        "expires": row.1,
    })))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/plans", get(plans))
        .route("/checkout", post(checkout))
        .route("/gift", post(gift))
        .route("/redeem", post(redeem))
        .route("/status", get(status))
}
