//! SFU integration for group calls (plan Section 8, Phase 3).
//! wire oxpulse-sfu-kit — simulcast (180p/360p/720p), fanout, per-viewer layer selection via REMB.

use crate::db::AppState;
use crate::utils::AppError;

pub async fn create_room(
    _state: &AppState,
    _call_id: uuid::Uuid,
    _max_participants: u32,
) -> Result<(), AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub async fn add_peer(
    _state: &AppState,
    _call_id: uuid::Uuid,
    _user_id: uuid::Uuid,
) -> Result<(), AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub async fn remove_peer(
    _state: &AppState,
    _call_id: uuid::Uuid,
    _user_id: uuid::Uuid,
) -> Result<(), AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}
