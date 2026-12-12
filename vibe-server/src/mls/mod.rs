//! Server-side MLS integration points (plan Section 8).
//! The crypto itself lives in vibe-core behind feature `mls` (OpenMLS). Until enabled,
//! we store placeholder group state so the REST/WS pipeline works end-to-end.

use crate::utils::AppError;

/// Placeholder group state (random group id) until `--features mls` is on.
/// replace with openmls MlsGroup serialized state (vibe-core feature `mls`).
pub fn create_group_state() -> Result<Vec<u8>, AppError> {
    use rand::RngCore;
    let mut bytes = vec![0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    Ok(bytes)
}

pub fn encrypt_message(_group_state: &[u8], _plaintext: &[u8]) -> Result<(Vec<u8>, u64), AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub fn decrypt_message(
    _group_state: &[u8],
    _ciphertext: &[u8],
    _epoch: u64,
) -> Result<Vec<u8>, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub fn add_member_commit(_group_state: &[u8], _key_package: &[u8]) -> Result<Vec<u8>, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub fn remove_member_commit(_group_state: &[u8], _leaf_index: u32) -> Result<Vec<u8>, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub fn key_rotation(_group_state: &[u8]) -> Result<Vec<u8>, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}
