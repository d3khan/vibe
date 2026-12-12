//! Password hashing (argon2id), JWT (RS256), misc encoding helpers.

use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("password hash error: {0}")]
    Hash(String),
    #[error("jwt error: {0}")]
    Jwt(#[from] jsonwebtoken::errors::Error),
    #[error("bad key material: {0}")]
    Key(String),
}

/// argon2id, memory=64MB, time=3, parallelism=4 (plan Section 11).
pub fn hash_password(password: &str) -> Result<String, CryptoError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        argon2::Params::new(64 * 1024, 3, 4, None).map_err(|e| CryptoError::Hash(e.to_string()))?,
    );
    Ok(argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| CryptoError::Hash(e.to_string()))?
        .to_string())
}

pub fn verify_password(password: &str, hash: &str) -> Result<bool, CryptoError> {
    let parsed = PasswordHash::new(hash).map_err(|e| CryptoError::Hash(e.to_string()))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String, // user id
    pub sid: String, // session id
    pub typ: String, // "access" | "refresh"
    pub exp: usize,
    pub iat: usize,
    pub kid: String, // set to your active key id
}

pub fn issue_jwt(
    private_key_pem: &[u8],
    kid: &str,
    user_id: &str,
    session_id: &str,
    typ: &str,
    ttl_secs: u64,
) -> Result<String, CryptoError> {
    let now = chrono::Utc::now().timestamp() as usize;
    let claims = Claims {
        sub: user_id.into(),
        sid: session_id.into(),
        typ: typ.into(),
        exp: now + ttl_secs as usize,
        iat: now,
        kid: kid.into(),
    };
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.into());
    let key =
        EncodingKey::from_rsa_pem(private_key_pem).map_err(|e| CryptoError::Key(e.to_string()))?;
    Ok(encode(&header, &claims, &key)?)
}

pub fn verify_jwt(public_key_pem: &[u8], token: &str) -> Result<Claims, CryptoError> {
    let key =
        DecodingKey::from_rsa_pem(public_key_pem).map_err(|e| CryptoError::Key(e.to_string()))?;
    let mut validation = Validation::new(Algorithm::RS256);
    validation.validate_exp = true;
    Ok(decode::<Claims>(token, &key, &validation)?.claims)
}

pub fn b64_encode(data: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(data)
}

pub fn b64_decode(data: &str) -> Result<Vec<u8>, CryptoError> {
    URL_SAFE_NO_PAD
        .decode(data)
        .map_err(|e| CryptoError::Key(e.to_string()))
}
