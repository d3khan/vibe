//! OpenMLS (RFC 9420) wrapper — E2E encryption for 1:1 and group chats (plan Section 3/8).
//!
//! Default build uses the stub so the workspace compiles without the heavy OpenMLS tree.
//! build with `--features mls` and replace the stubs with real OpenMLS calls
//! (MlsGroup::new, add_members, create_message, decrypt, Welcome/KeyPackage sync).

#[derive(Debug, thiserror::Error)]
pub enum MlsError {
    #[error("mls feature not enabled — build with --features mls ()")]
    NotEnabled,
    #[error("mls error: {0}")]
    Other(String),
}

pub struct MlsSession {
    // (feature `mls`): openmls::prelude::MlsGroup + openmls_rust_crypto provider
    pub group_id: Vec<u8>,
    pub epoch: u64,
}

impl MlsSession {
    pub fn create_group() -> Result<Self, MlsError> {
        Err(MlsError::NotEnabled)
    }

    pub fn encrypt(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, MlsError> {
        let _ = plaintext;
        Err(MlsError::NotEnabled)
    }

    pub fn decrypt(&mut self, ciphertext: &[u8]) -> Result<Vec<u8>, MlsError> {
        let _ = ciphertext;
        Err(MlsError::NotEnabled)
    }

    pub fn add_members(&mut self, _key_packages: &[Vec<u8>]) -> Result<Vec<u8>, MlsError> {
        Err(MlsError::NotEnabled)
    }

    pub fn export_state(&self) -> Vec<u8> {
        self.group_id.clone()
    }
}
