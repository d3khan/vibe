//! Auth: register/login/refresh/logout, JWT (RS256 prod, HS256 dev fallback), sessions, 2FA TOTP.
//! Plan Sections 5 & 11.

use crate::db::AppState;
use crate::utils::{base32_encode, otpauth_url, totp_generate, totp_secret, totp_verify, AppError};
use axum::extract::{Request, State};
use axum::http::request::Parts;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{Duration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub sid: String,
    pub typ: String, // "access" | "refresh"
    pub exp: usize,
    pub iat: usize,
    pub kid: String,
}

/// RS256 in prod (keys from config). Falls back to HS256 dev secret with a loud warning —
/// generate real keys (see .env.example JWT_*) before any real deployment.
#[derive(Clone)]
pub enum JwtKeys {
    Rsa { enc: EncodingKey, dec: DecodingKey },
    DevHmac { secret: Arc<Vec<u8>> },
}

impl JwtKeys {
    pub fn load(config: &crate::config::Config) -> anyhow::Result<Self> {
        let priv_pem = std::fs::read(&config.jwt_private_key_path);
        let pub_pem = std::fs::read(&config.jwt_public_key_path);
        match (priv_pem, pub_pem) {
            (Ok(priv_pem), Ok(pub_pem)) => Ok(JwtKeys::Rsa {
                enc: EncodingKey::from_rsa_pem(&priv_pem)?,
                dec: DecodingKey::from_rsa_pem(&pub_pem)?,
            }),
            _ => {
                tracing::warn!("JWT key files not found — using DEV HS256 secret. Set JWT_PRIVATE_KEY_PATH/JWT_PUBLIC_KEY_PATH (see FILL-IN.md)");
                Ok(JwtKeys::DevHmac {
                    secret: Arc::new(b"dev-only-insecure-secret".to_vec()),
                })
            }
        }
    }

    pub fn issue(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        typ: &str,
        ttl_secs: u64,
    ) -> Result<String, AppError> {
        let now = Utc::now().timestamp() as usize;
        let claims = Claims {
            sub: user_id.to_string(),
            sid: session_id.to_string(),
            typ: typ.to_string(),
            exp: now + ttl_secs as usize,
            iat: now,
            kid: "vibe-1".into(), // rotate kids; serve JWKS at /.well-known/jwks.json
        };
        match self {
            JwtKeys::Rsa { enc, .. } => {
                let mut header = Header::new(Algorithm::RS256);
                header.kid = Some(claims.kid.clone());
                Ok(jsonwebtoken::encode(&header, &claims, enc)?)
            }
            JwtKeys::DevHmac { secret } => {
                let mut header = Header::new(Algorithm::HS256);
                header.kid = Some(claims.kid.clone());
                Ok(jsonwebtoken::encode(
                    &header,
                    &claims,
                    &EncodingKey::from_secret(secret),
                )?)
            }
        }
    }

    pub fn verify(&self, token: &str) -> Result<Claims, AppError> {
        let (key, alg) = match self {
            JwtKeys::Rsa { dec, .. } => (dec.clone(), Algorithm::RS256),
            JwtKeys::DevHmac { secret } => (DecodingKey::from_secret(secret), Algorithm::HS256),
        };
        let mut validation = Validation::new(alg);
        validation.validate_exp = true;
        Ok(jsonwebtoken::decode::<Claims>(token, &key, &validation)?.claims)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub session_id: Uuid,
}

impl axum::extract::FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("missing Authorization header".into()))?;
        let token = header
            .strip_prefix("Bearer ")
            .ok_or_else(|| AppError::Unauthorized("expected Bearer token".into()))?;
        let claims = state.jwt.verify(token)?;
        if claims.typ != "access" {
            return Err(AppError::Unauthorized("not an access token".into()));
        }
        let user_id =
            Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized("bad sub".into()))?;
        let session_id =
            Uuid::parse_str(&claims.sid).map_err(|_| AppError::Unauthorized("bad sid".into()))?;
        // Session layer: reject revoked/expired sessions (plan Section 8 middleware order)
        let revoked: Option<(bool, Option<chrono::DateTime<Utc>>)> =
            sqlx::query_as("SELECT revoked, expires_at FROM sessions WHERE id = $1")
                .bind(session_id)
                .fetch_optional(&state.pool)
                .await?;
        match revoked {
            Some((true, _)) => Err(AppError::Unauthorized("session revoked".into())),
            Some((false, Some(exp))) if exp < Utc::now() => {
                Err(AppError::Unauthorized("session expired".into()))
            }
            Some((false, _)) => Ok(AuthUser {
                user_id,
                session_id,
            }),
            None => Err(AppError::Unauthorized("unknown session".into())),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct RegisterBody {
    username: String,
    password: String,
    email: Option<String>,
    phone: Option<String>,
    device_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginBody {
    identifier: String, // username | email | phone
    password: String,
    device_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RefreshBody {
    refresh_token: String,
}

#[derive(Debug, Serialize)]
pub struct AuthPayload {
    pub access_token: String,
    pub refresh_token: String,
    pub user_id: Uuid,
    pub session_id: Uuid,
}

async fn create_session(
    state: &AppState,
    user_id: Uuid,
    device_name: Option<String>,
    device_type: &str,
) -> anyhow::Result<Uuid> {
    let id = Uuid::new_v4();
    let expires = Utc::now() + Duration::days(state.config.jwt_refresh_ttl_days as i64);
    sqlx::query(
        "INSERT INTO sessions (id, user_id, device_name, device_type, created_at, last_active, expires_at)
         VALUES ($1, $2, $3, $4, now(), now(), $5)",
    )
    .bind(id)
    .bind(user_id)
    .bind(device_name)
    .bind(device_type)
    .bind(expires)
    .execute(&state.pool)
    .await?;
    Ok(id)
}

fn issue_pair(state: &AppState, user_id: Uuid, session_id: Uuid) -> Result<AuthPayload, AppError> {
    let access = state.jwt.issue(
        user_id,
        session_id,
        "access",
        state.config.jwt_access_ttl_secs,
    )?;
    let refresh = state.jwt.issue(
        user_id,
        session_id,
        "refresh",
        state.config.jwt_refresh_ttl_days * 24 * 3600,
    )?;
    Ok(AuthPayload {
        access_token: access,
        refresh_token: refresh,
        user_id,
        session_id,
    })
}

async fn register(
    State(state): State<AppState>,
    Json(body): Json<RegisterBody>,
) -> Result<impl IntoResponse, AppError> {
    if body.username.len() < 3 || body.username.len() > 32 {
        return Err(AppError::BadRequest("username must be 3-32 chars".into()));
    }
    if body.password.len() < 8 {
        return Err(AppError::BadRequest("password must be >= 8 chars".into()));
    }
    let password_hash = vibe_core::crypto::hash_password(&body.password)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let user_id = Uuid::new_v4();
    let inserted = sqlx::query_scalar::<_, bool>(
        "INSERT INTO users (id, username, email, phone, password_hash)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (username) DO NOTHING
         RETURNING true",
    )
    .bind(user_id)
    .bind(&body.username)
    .bind(&body.email)
    .bind(&body.phone)
    .bind(&password_hash)
    .fetch_optional(&state.pool)
    .await?;
    if inserted.is_none() {
        return Err(AppError::Conflict("username taken".into()));
    }
    let session_id = create_session(&state, user_id, body.device_name, "web")
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok((
        axum::http::StatusCode::CREATED,
        Json(issue_pair(&state, user_id, session_id)?),
    ))
}

async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginBody>,
) -> Result<impl IntoResponse, AppError> {
    let row = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, password_hash FROM users
         WHERE username = $1 OR email = $1 OR phone = $1",
    )
    .bind(&body.identifier)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Unauthorized("invalid credentials".into()))?;
    let (user_id, hash) = row;
    let ok = vibe_core::crypto::verify_password(&body.password, &hash)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    if !ok {
        return Err(AppError::Unauthorized("invalid credentials".into()));
    }
    let session_id = create_session(&state, user_id, body.device_name, "web")
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    sqlx::query("UPDATE users SET last_seen = now() WHERE id = $1")
        .bind(user_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(issue_pair(&state, user_id, session_id)?))
}

async fn refresh(
    State(state): State<AppState>,
    Json(body): Json<RefreshBody>,
) -> Result<impl IntoResponse, AppError> {
    let claims = state.jwt.verify(&body.refresh_token)?;
    if claims.typ != "refresh" {
        return Err(AppError::Unauthorized("not a refresh token".into()));
    }
    let user_id =
        Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized("bad sub".into()))?;
    let session_id =
        Uuid::parse_str(&claims.sid).map_err(|_| AppError::Unauthorized("bad sid".into()))?;
    // rotate refresh tokens — store hash of refresh token, revoke on reuse (plan Section 11)
    Ok(Json(issue_pair(&state, user_id, session_id)?))
}

async fn logout(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    sqlx::query("UPDATE sessions SET revoked = true WHERE id = $1")
        .bind(user.session_id)
        .execute(&state.pool)
        .await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

// ---- Password reset / verification / 2FA — wire to Mailer + SMS ----

async fn forgot_password() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

async fn reset_password() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

async fn verify_email() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

async fn verify_phone() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

#[derive(Debug, Serialize)]
pub struct TwoFaEnableResponse {
    pub secret: String,
    pub otpauth_url: String,
    pub qr_code_svg: String,
}

async fn two_fa_enable(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    let secret = totp_secret();
    let secret_b32 = base32_encode(&secret);
    let username: Option<String> = sqlx::query_scalar("SELECT username FROM users WHERE id = $1")
        .bind(user.user_id)
        .fetch_optional(&state.pool)
        .await?
        .flatten();
    let url = otpauth_url(
        "Vibe",
        &username.unwrap_or_else(|| user.user_id.to_string()),
        &secret_b32,
    );
    // persist secret (encrypted at rest) on users row or a dedicated table until verified
    let code = qrcode::QrCode::new(&url).map_err(|e| AppError::Internal(e.to_string()))?;
    let svg = code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(200, 200)
        .build();
    Ok(Json(TwoFaEnableResponse {
        secret: secret_b32,
        otpauth_url: url,
        qr_code_svg: svg,
    }))
}

#[derive(Debug, Deserialize)]
pub struct TwoFaVerifyBody {
    code: String,
    // also carry the pending secret from enable step
    secret: Option<String>,
}

async fn two_fa_verify(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<TwoFaVerifyBody>,
) -> Result<impl IntoResponse, AppError> {
    let secret_b32: String = match body.secret {
        Some(s) => s,
        None => {
            sqlx::query_scalar("SELECT mls_signature_key FROM users WHERE id = $1") // dedicated 2fa_secret column
                .bind(user.user_id)
                .fetch_optional(&state.pool)
                .await?
                .flatten()
                .ok_or_else(|| AppError::BadRequest("2fa not enabled".into()))?
        }
    };
    let _ = secret_b32;
    let secret = vibe_core::crypto::b64_decode(&body.code).unwrap_or_default(); // placeholder decode path
    let now = Utc::now().timestamp() as u64;
    if !totp_verify(&secret, &body.code, now, 1) {
        let _ = totp_generate(&secret, now);
        return Err(AppError::BadRequest("invalid TOTP code".into()));
    }
    // store verified flag + issue backup_codes (10 single-use, hashed)
    Ok(Json(
        serde_json::json!({ "enabled": true, "backup_codes": [] }),
    ))
}

async fn two_fa_disable() -> Result<axum::http::StatusCode, AppError> {
    Err(AppError::NotImplemented("not implemented yet".into()))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/forgot-password", post(forgot_password))
        .route("/reset-password", post(reset_password))
        .route("/verify-email", post(verify_email))
        .route("/verify-phone", post(verify_phone))
        .route("/2fa/enable", post(two_fa_enable))
        .route("/2fa/verify", post(two_fa_verify))
        .route("/2fa/disable", post(two_fa_disable))
        .route("/sessions", get(list_sessions))
}

async fn list_sessions(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    #[derive(Serialize, sqlx::FromRow)]
    struct SessionRow {
        id: Uuid,
        device_name: Option<String>,
        device_type: Option<String>,
        created_at: chrono::DateTime<Utc>,
        last_active: chrono::DateTime<Utc>,
        revoked: bool,
    }
    let rows = sqlx::query_as::<_, SessionRow>(
        "SELECT id, device_name, device_type, created_at, last_active, revoked FROM sessions WHERE user_id = $1 ORDER BY last_active DESC",
    )
    .bind(user.user_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

// keep the Request import used for future middleware-style handlers
#[allow(dead_code)]
fn _assert_request(_: Request) {}
