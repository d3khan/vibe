//! Premium entitlements (plan Section 8, Phase 4): Stripe checkout sessions + gift cards + perks.
//! stripe-rust crate or raw REST with STRIPE_SECRET_KEY; apply entitlements on webhook.

use crate::db::AppState;
use crate::utils::AppError;

pub async fn create_checkout_session(
    _state: &AppState,
    _user_id: uuid::Uuid,
    _price_id: &str,
) -> Result<String, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub async fn apply_entitlement(
    _state: &AppState,
    _user_id: uuid::Uuid,
    _tier: &str,
    _provider_sub_id: &str,
) -> Result<(), AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub async fn cancel_at_period_end(_state: &AppState, _user_id: uuid::Uuid) -> Result<(), AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}
