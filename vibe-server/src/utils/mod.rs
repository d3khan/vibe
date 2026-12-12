//! Error type, pagination, rate limiting, TOTP (RFC 6238) — plan Sections 8/11.

use axum::extract::State;
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use hmac::Mac;
use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("unauthorized: {0}")]
    Unauthorized(String),
    #[error("forbidden")]
    Forbidden,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("too many requests")]
    TooManyRequests,
    #[error("not implemented yet: {0}")]
    NotImplemented(String),
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error(transparent)]
    Jwt(#[from] jsonwebtoken::errors::Error),
    #[error("internal: {0}")]
    Internal(String),
}

impl AppError {
    fn status(&self) -> StatusCode {
        match self {
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
            AppError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            AppError::NotImplemented(_) => StatusCode::NOT_IMPLEMENTED,
            AppError::Sqlx(_) | AppError::Jwt(_) | AppError::Internal(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();
        if status.is_server_error() {
            tracing::error!(error = %self, "internal error");
        }
        (
            status,
            Json(serde_json::json!({ "error": self.to_string() })),
        )
            .into_response()
    }
}

#[derive(Debug, Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

/// Simple per-key sliding window rate limiter backed by moka.
/// Limits (plan Section 11): auth 5/min/IP, API 100/min/user, WS 50 msg/s.
#[derive(Clone)]
pub struct RateLimiter {
    buckets: moka::future::Cache<String, Arc<std::sync::Mutex<(u32, Instant)>>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            buckets: moka::future::Cache::builder()
                .time_to_live(Duration::from_secs(120))
                .build(),
        }
    }

    pub async fn check(&self, key: &str, limit: u32, window: Duration) -> bool {
        let entry = self
            .buckets
            .get_with(key.to_string(), async {
                Arc::new(std::sync::Mutex::new((0u32, Instant::now())))
            })
            .await;
        let mut guard = entry.lock().unwrap();
        if guard.1.elapsed() >= window {
            *guard = (0, Instant::now());
        }
        guard.0 += 1;
        guard.0 <= limit
    }
}

pub async fn rate_limit_middleware(
    State(state): State<crate::db::AppState>,
    req: Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> Response {
    let path = req.uri().path().to_string();
    let ip = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .split(',')
        .next()
        .unwrap_or("unknown")
        .trim()
        .to_string();
    let is_auth = path.starts_with("/api/v1/auth");
    let (limit, window) = if is_auth {
        (5, Duration::from_secs(60))
    } else {
        (100, Duration::from_secs(60))
    };
    let key = format!("{}:{}", ip, if is_auth { "auth" } else { "api" });
    if !state.rate.check(&key, limit, window).await {
        return AppError::TooManyRequests.into_response();
    }
    next.run(req).await
}

// ---------------- TOTP (RFC 6238, SHA-1, 6 digits, 30s) ----------------

pub fn base32_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::new();
    let mut buf: u32 = 0;
    let mut bits = 0;
    for &b in data {
        buf = (buf << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buf >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buf << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

pub fn totp_generate(secret: &[u8], timestamp_secs: u64) -> String {
    let counter = timestamp_secs / 30;
    let msg = counter.to_be_bytes();
    let mut mac = hmac::Hmac::<sha1::Sha1>::new_from_slice(secret).expect("hmac key");
    mac.update(&msg);
    let result = mac.finalize().into_bytes();
    let offset = (result[19] & 0x0f) as usize;
    let code = ((result[offset] & 0x7f) as u32) << 24
        | (result[offset + 1] as u32) << 16
        | (result[offset + 2] as u32) << 8
        | result[offset + 3] as u32;
    format!("{:06}", code % 1_000_000)
}

pub fn totp_verify(secret: &[u8], code: &str, timestamp_secs: u64, skew: u64) -> bool {
    for i in 0..=skew {
        let t = timestamp_secs / 30;
        let candidate = if t >= i { t - i } else { 0 };
        if totp_generate(secret, candidate * 30) == code {
            return true;
        }
        if totp_generate(secret, (t + i + 1) * 30) == code {
            return true;
        }
    }
    false
}

pub fn totp_secret() -> Vec<u8> {
    use rand::RngCore;
    let mut bytes = [0u8; 20];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.to_vec()
}

pub fn otpauth_url(issuer: &str, account: &str, secret_b32: &str) -> String {
    format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}",
        issuer, account, secret_b32, issuer
    )
}
