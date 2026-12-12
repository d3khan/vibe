//! Push notifications (plan Section 8): FCM (Android) + APNs (iOS) + push_queue worker + SMTP mailer.

use crate::config::Config;
use crate::db::AppState;
use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::time::Duration;
use uuid::Uuid;

// ---------------- SMTP mailer (verify-email, reset-password, gift cards) ----------------

#[derive(Clone)]
pub struct Mailer {
    transport: Option<AsyncSmtpTransport<Tokio1Executor>>,
    from: String,
}

impl Mailer {
    pub fn new(config: &Config) -> Self {
        let transport = if config.smtp_host.is_empty() || config.smtp_host.contains('<') {
            tracing::warn!("SMTP not configured (SMTP_* in .env) — emails will be logged only");
            None
        } else {
            let creds = Credentials::new(config.smtp_user.clone(), config.smtp_password.clone());
            let t = AsyncSmtpTransport::<Tokio1Executor>::relay(&config.smtp_host)
                .unwrap()
                .port(config.smtp_port)
                .credentials(creds)
                .build();
            Some(t)
        };
        Self {
            transport,
            from: config.smtp_from.clone(),
        }
    }

    pub async fn send(&self, to: &str, subject: &str, body: &str) {
        let from: Mailbox = match self.from.parse() {
            Ok(m) => m,
            Err(_) => return,
        };
        let to_mailbox: Mailbox = match to.parse() {
            Ok(m) => m,
            Err(_) => return,
        };
        let to_addr = to_mailbox.to_string();
        let msg = match Message::builder()
            .from(from)
            .to(to_mailbox)
            .subject(subject)
            .body(body.to_string())
        {
            Ok(m) => m,
            Err(e) => {
                tracing::error!(error = %e, "bad email");
                return;
            }
        };
        match &self.transport {
            Some(t) => {
                if let Err(e) = t.send(msg).await {
                    tracing::error!(error = %e, %to_addr, "smtp send failed");
                }
            }
            None => {
                tracing::info!(%to_addr, %subject, %body, "email (SMTP not configured — logged only)")
            }
        }
    }
}

// ---------------- push queue ----------------

pub async fn enqueue_message_push(
    state: &AppState,
    chat_id: Uuid,
    sender_id: Uuid,
    message_id: Uuid,
) {
    let members: Vec<(Uuid, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT gm.user_id, u.fcm_token, u.apns_token FROM group_members gm
         JOIN users u ON u.id = gm.user_id
         WHERE gm.group_id = $1 AND gm.user_id != $2",
    )
    .bind(chat_id)
    .bind(sender_id)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();
    for (user_id, fcm, apns) in members {
        let payload = serde_json::json!({
            "type": "message_new",
            "chat_id": chat_id,
            "message_id": message_id,
            "sender_id": sender_id,
        });
        if let Some(token) = fcm {
            let _ = sqlx::query(
                "INSERT INTO push_queue (user_id, platform, payload, priority) VALUES ($1, 'fcm', $2, 'high')",
            )
            .bind(user_id)
            .bind(serde_json::json!({ "token": token, "data": payload }))
            .execute(&state.pool)
            .await;
        }
        if let Some(token) = apns {
            let _ = sqlx::query(
                "INSERT INTO push_queue (user_id, platform, payload, priority) VALUES ($1, 'apns', $2, 'high')",
            )
            .bind(user_id)
            .bind(serde_json::json!({ "token": token, "data": payload }))
            .execute(&state.pool)
            .await;
        }
    }
}

/// Background worker: drains push_queue with retries (plan Section 8).
pub async fn run_push_queue_worker(state: AppState) {
    let mut ticker = tokio::time::interval(Duration::from_secs(5));
    loop {
        ticker.tick().await;
        let due: Vec<(i64, Uuid, String, serde_json::Value, i32)> = match sqlx::query_as(
            "SELECT id, user_id, platform, payload, attempts FROM push_queue
             WHERE sent_at IS NULL AND next_retry <= now() AND attempts < max_attempts ORDER BY id LIMIT 100",
        )
        .fetch_all(&state.pool)
        .await
        {
            Ok(rows) => rows,
            Err(e) => {
                tracing::error!(error = %e, "push_queue poll failed");
                continue;
            }
        };
        for (id, user_id, platform, payload, attempts) in due {
            let ok = match platform.as_str() {
                "fcm" => send_fcm(&state, &payload).await,
                "apns" => send_apns(&state, &payload).await,
                _ => false,
            };
            if ok {
                let _ = sqlx::query("UPDATE push_queue SET sent_at = now() WHERE id = $1")
                    .bind(id)
                    .execute(&state.pool)
                    .await;
            } else {
                let _ = sqlx::query(
                    "UPDATE push_queue SET attempts = $2, next_retry = now() + interval '30 seconds' WHERE id = $1",
                )
                .bind(id)
                .bind(attempts + 1)
                .execute(&state.pool)
                .await;
            }
            let _ = user_id;
        }
        // give up after max_attempts to avoid an infinite loop on bad tokens
        let _ = sqlx::query(
            "UPDATE push_queue SET sent_at = now() WHERE sent_at IS NULL AND attempts >= max_attempts",
        )
        .execute(&state.pool)
        .await;
    }
}

/// FCM HTTP v1 API: OAuth2 JWT (service account) -> access token -> messages:send.
/// cache the access token until expiry instead of fetching per message.
async fn send_fcm(state: &AppState, payload: &serde_json::Value) -> bool {
    let Ok(raw) = std::fs::read_to_string(&state.config.fcm_service_account_json_path) else {
        tracing::warn!("FCM service account JSON missing (FCM_SERVICE_ACCOUNT_JSON_PATH)");
        return false;
    };
    let sa: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let project_id = sa["project_id"].as_str().unwrap_or("").to_string();
    let client_email = sa["client_email"].as_str().unwrap_or("").to_string();
    let private_key = sa["private_key"].as_str().unwrap_or("").to_string();
    if project_id.is_empty() || private_key.is_empty() {
        return false;
    }
    let now = chrono::Utc::now().timestamp();
    let claims = serde_json::json!({
        "iss": client_email,
        "scope": "https://www.googleapis.com/auth/firebase.messaging",
        "aud": "https://oauth2.googleapis.com/token",
        "iat": now,
        "exp": now + 3600,
    });
    let Ok(key) = jsonwebtoken::EncodingKey::from_rsa_pem(private_key.as_bytes()) else {
        return false;
    };
    let Ok(jwt) = jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256),
        &claims,
        &key,
    ) else {
        return false;
    };
    let client = reqwest::Client::new();
    let token_resp = client
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
            ("assertion", &jwt),
        ])
        .send()
        .await;
    let Ok(token_resp) = token_resp else {
        return false;
    };
    let token_json: serde_json::Value = match token_resp.json().await {
        Ok(v) => v,
        Err(_) => return false,
    };
    let access_token = token_json["access_token"]
        .as_str()
        .unwrap_or("")
        .to_string();
    if access_token.is_empty() {
        return false;
    }
    let token = payload["token"].as_str().unwrap_or("").to_string();
    let mut data: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if let Some(obj) = payload["data"].as_object() {
        for (k, v) in obj {
            data.insert(k.clone(), v.as_str().unwrap_or("").to_string());
        }
    }
    let body = serde_json::json!({
        "message": {
            "token": token,
            "data": data,
            "android": { "priority": "HIGH" },
        }
    });
    let resp = client
        .post(format!(
            "https://fcm.googleapis.com/v1/projects/{}/messages:send",
            project_id
        ))
        .bearer_auth(access_token)
        .json(&body)
        .send()
        .await;
    match resp {
        Ok(r) if r.status().is_success() => true,
        Ok(r) => {
            tracing::warn!(status = %r.status(), "fcm send failed");
            false
        }
        Err(_) => false,
    }
}

/// APNs HTTP/2 with ES256 token from the .p8 key.
/// implement fully (jsonwebtoken from_ec_pem, POST https://api.push.apple.com/3/device/<token>);
/// stubbed to keep the scaffold light — iOS is web-only at launch per plan Section 1.
async fn send_apns(_state: &AppState, _payload: &serde_json::Value) -> bool {
    false
}
