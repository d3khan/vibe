//! Config from env (plan Section 8). See .env.example — every there lands here.

use std::path::PathBuf;

fn env(key: &str) -> anyhow::Result<String> {
    std::env::var(key).map_err(|_| anyhow::anyhow!("missing env var {key} — see .env.example"))
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

/// First non-empty of the given keys (lets Neon's AWS_* vars fill the R2_* fields unchanged).
fn env_any(keys: &[&str]) -> anyhow::Result<String> {
    for k in keys {
        if let Ok(v) = std::env::var(k) {
            if !v.is_empty() {
                return Ok(v);
            }
        }
    }
    anyhow::bail!("missing env var (tried: {})", keys.join(", "))
}

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub database_url_unpooled: String,
    pub api_base_url: String,
    pub cors_origins: Vec<String>,
    pub tls_cert_path: Option<PathBuf>,
    pub tls_key_path: Option<PathBuf>,
    pub jwt_private_key_path: PathBuf,
    pub jwt_public_key_path: PathBuf,
    pub jwt_access_ttl_secs: u64,
    pub jwt_refresh_ttl_days: u64,
    pub r2_account_id: String,
    pub r2_endpoint: String,
    pub r2_region: String,
    pub r2_access_key_id: String,
    pub r2_secret_access_key: String,
    pub r2_bucket: String,
    pub r2_public_base_url: String,
    pub r2_presign_ttl_secs: u64,
    pub fcm_service_account_json_path: PathBuf,
    pub fcm_sender_id: String,
    pub apns_key_path: PathBuf,
    pub apns_key_id: String,
    pub apns_team_id: String,
    pub apns_bundle_id: String,
    pub apns_use_sandbox: bool,
    pub turn_shared_secret: String,
    pub turn_realm: String,
    pub turn_public_ip: String,
    pub stripe_secret_key: String,
    pub stripe_webhook_secret: String,
    pub stripe_price_monthly: String,
    pub stripe_price_yearly: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_user: String,
    pub smtp_password: String,
    pub smtp_from: String,
    pub ios_web_access: String,
    pub block_android_web: bool,
    pub server_port: u16,
    pub customer_care_user_id: uuid::Uuid,
    pub moderation_keywords: Vec<String>,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let tls_cert_path = env_or("TLS_CERT_PATH", "");
        let tls_key_path = env_or("TLS_KEY_PATH", "");
        Ok(Self {
            database_url: env("DATABASE_URL")?,
            database_url_unpooled: env_or("DATABASE_URL_UNPOOLED", ""),
            api_base_url: env_or("API_BASE_URL", "http://localhost:8080"),
            cors_origins: env_or("CORS_ALLOWED_ORIGINS", "http://localhost:8080")
                .split(',')
                .map(|s| s.trim().to_string())
                .collect(),
            tls_cert_path: if tls_cert_path.is_empty() {
                None
            } else {
                Some(PathBuf::from(tls_cert_path))
            },
            tls_key_path: if tls_key_path.is_empty() {
                None
            } else {
                Some(PathBuf::from(tls_key_path))
            },
            jwt_private_key_path: PathBuf::from(env_or("JWT_PRIVATE_KEY_PATH", "jwt_private.pem")),
            jwt_public_key_path: PathBuf::from(env_or("JWT_PUBLIC_KEY_PATH", "jwt_public.pem")),
            jwt_access_ttl_secs: env_or("JWT_ACCESS_TTL_SECS", "900").parse()?,
            jwt_refresh_ttl_days: env_or("JWT_REFRESH_TTL_DAYS", "30").parse()?,
            r2_account_id: env_or("R2_ACCOUNT_ID", ""),
            r2_endpoint: {
                let e = env_or("R2_ENDPOINT", "");
                if e.is_empty() {
                    env_or("AWS_ENDPOINT_URL_S3", "")
                } else {
                    e
                }
            },
            r2_region: {
                let r = env_or("R2_REGION", "");
                if r.is_empty() {
                    env_or("AWS_REGION", "auto")
                } else {
                    r
                }
            },
            r2_access_key_id: env_any(&["R2_ACCESS_KEY_ID", "AWS_ACCESS_KEY_ID"])?,
            r2_secret_access_key: env_any(&["R2_SECRET_ACCESS_KEY", "AWS_SECRET_ACCESS_KEY"])?,
            r2_bucket: env_any(&["R2_BUCKET", "AWS_S3_BUCKET"])
                .unwrap_or_else(|_| "vibe-media".into()),
            r2_public_base_url: env_or("R2_PUBLIC_BASE_URL", ""),
            r2_presign_ttl_secs: env_or("R2_PRESIGN_TTL_SECS", "900").parse()?,
            fcm_service_account_json_path: PathBuf::from(env_or(
                "FCM_SERVICE_ACCOUNT_JSON_PATH",
                "fcm-service-account.json",
            )),
            fcm_sender_id: env_or("FCM_SENDER_ID", ""),
            apns_key_path: PathBuf::from(env_or("APNS_KEY_PATH", "")),
            apns_key_id: env_or("APNS_KEY_ID", ""),
            apns_team_id: env_or("APNS_TEAM_ID", ""),
            apns_bundle_id: env_or("APNS_BUNDLE_ID", "com.vibe.app"),
            apns_use_sandbox: env_or("APNS_USE_SANDBOX", "true") == "true",
            turn_shared_secret: env_or("TURN_SHARED_SECRET", ""),
            turn_realm: env_or("TURN_REALM", "vibe.app"),
            turn_public_ip: env_or("TURN_PUBLIC_IP", ""),
            stripe_secret_key: env_or("STRIPE_SECRET_KEY", ""),
            stripe_webhook_secret: env_or("STRIPE_WEBHOOK_SECRET", ""),
            stripe_price_monthly: env_or("STRIPE_PRICE_MONTHLY", ""),
            stripe_price_yearly: env_or("STRIPE_PRICE_YEARLY", ""),
            smtp_host: env_or("SMTP_HOST", ""),
            smtp_port: env_or("SMTP_PORT", "587").parse()?,
            smtp_user: env_or("SMTP_USER", ""),
            smtp_password: env_or("SMTP_PASSWORD", ""),
            smtp_from: env_or("SMTP_FROM", "Vibe <no-reply@vibe.app>"),
            ios_web_access: env_or("IOS_WEB_ACCESS", "ComingSoon"),
            block_android_web: env_or("BLOCK_ANDROID_WEB", "true") == "true",
            server_port: env_or("SERVER_PORT", "8080").parse()?,
            customer_care_user_id: env_or(
                "CUSTOMER_CARE_USER_ID",
                "00000000-0000-0000-0000-000000000000",
            )
            .parse()?,
            moderation_keywords: env_or("MODERATION_KEYWORDS", "")
                .split(',')
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
        })
    }
}
