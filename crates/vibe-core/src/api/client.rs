use crate::models::*;
use reqwest::StatusCode;
use serde::de::DeserializeOwned;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("http {0}: {1}")]
    Http(StatusCode, String),
    #[error(transparent)]
    Transport(#[from] reqwest::Error),
    #[error("not implemented on server yet (501)")]
    NotImplemented,
}

/// REST client. `base_url` e.g. `https://api.vibe.app`.
pub struct ApiClient {
    http: reqwest::Client,
    base_url: String,
    access_token: Option<String>,
}

impl ApiClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            access_token: None,
        }
    }

    pub fn set_access_token(&mut self, token: impl Into<String>) {
        self.access_token = Some(token.into());
    }

    fn authed(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.access_token {
            Some(t) => req.bearer_auth(t),
            None => req,
        }
    }

    async fn send<T: DeserializeOwned>(&self, req: reqwest::RequestBuilder) -> Result<T, ApiError> {
        let resp = req.send().await?;
        let status = resp.status();
        if status == StatusCode::NOT_IMPLEMENTED {
            return Err(ApiError::NotImplemented);
        }
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(ApiError::Http(status, body));
        }
        Ok(resp.json::<T>().await?)
    }

    // ---- Auth (plan Section 5) ----
    pub async fn register(&self, body: serde_json::Value) -> Result<AuthResponse, ApiError> {
        self.send(
            self.http
                .post(format!("{}/api/v1/auth/register", self.base_url))
                .json(&body),
        )
        .await
    }

    pub async fn login(&self, body: serde_json::Value) -> Result<AuthResponse, ApiError> {
        self.send(
            self.http
                .post(format!("{}/api/v1/auth/login", self.base_url))
                .json(&body),
        )
        .await
    }

    pub async fn refresh(&self, refresh_token: &str) -> Result<AuthResponse, ApiError> {
        self.send(
            self.http
                .post(format!("{}/api/v1/auth/refresh", self.base_url))
                .json(&serde_json::json!({ "refresh_token": refresh_token })),
        )
        .await
    }

    // ---- Users ----
    pub async fn me(&self) -> Result<User, ApiError> {
        self.send(self.authed(self.http.get(format!("{}/api/v1/users/me", self.base_url))))
            .await
    }

    pub async fn search_users(&self, q: &str, limit: u32) -> Result<Vec<PublicProfile>, ApiError> {
        self.send(self.authed(self.http.get(format!(
            "{}/api/v1/users/search?q={}&limit={}",
            self.base_url, q, limit
        ))))
        .await
    }

    // ---- Chats ----
    pub async fn list_chats(&self) -> Result<Vec<ChatSummary>, ApiError> {
        self.send(self.authed(self.http.get(format!("{}/api/v1/chats", self.base_url))))
            .await
    }

    pub async fn create_chat(&self, body: serde_json::Value) -> Result<Chat, ApiError> {
        self.send(
            self.authed(
                self.http
                    .post(format!("{}/api/v1/chats", self.base_url))
                    .json(&body),
            ),
        )
        .await
    }

    pub async fn list_messages(
        &self,
        chat_id: Uuid,
        before: Option<Uuid>,
        limit: u32,
    ) -> Result<Vec<Message>, ApiError> {
        let mut url = format!(
            "{}/api/v1/chats/{}/messages?limit={}",
            self.base_url, chat_id, limit
        );
        if let Some(b) = before {
            url.push_str(&format!("&before={}", b));
        }
        self.send(self.authed(self.http.get(url))).await
    }

    pub async fn send_message(
        &self,
        chat_id: Uuid,
        body: serde_json::Value,
    ) -> Result<Message, ApiError> {
        self.send(
            self.authed(
                self.http
                    .post(format!(
                        "{}/api/v1/chats/{}/messages",
                        self.base_url, chat_id
                    ))
                    .json(&body),
            ),
        )
        .await
    }

    // ---- Feed / posts ----
    pub async fn feed(
        &self,
        algo: &str,
        cursor: Option<String>,
    ) -> Result<serde_json::Value, ApiError> {
        let mut url = format!("{}/api/v1/feed?algo={}", self.base_url, algo);
        if let Some(c) = cursor {
            url.push_str(&format!("&cursor={}", c));
        }
        self.send(self.authed(self.http.get(url))).await
    }

    pub async fn create_post(&self, form: reqwest::multipart::Form) -> Result<Post, ApiError> {
        self.send(
            self.authed(
                self.http
                    .post(format!("{}/api/v1/posts", self.base_url))
                    .multipart(form),
            ),
        )
        .await
    }

    // ---- Stories ----
    pub async fn story_tray(&self) -> Result<serde_json::Value, ApiError> {
        self.send(
            self.authed(
                self.http
                    .get(format!("{}/api/v1/stories/tray", self.base_url)),
            ),
        )
        .await
    }

    // ---- Wallpapers ----
    pub async fn default_wallpapers(&self) -> Result<Vec<Wallpaper>, ApiError> {
        self.send(
            self.authed(
                self.http
                    .get(format!("{}/api/v1/wallpapers/defaults", self.base_url)),
            ),
        )
        .await
    }

    pub async fn my_wallpapers(&self) -> Result<Vec<Wallpaper>, ApiError> {
        self.send(
            self.authed(
                self.http
                    .get(format!("{}/api/v1/wallpapers/mine", self.base_url)),
            ),
        )
        .await
    }

    // ---- Settings ----
    pub async fn get_settings(&self) -> Result<UserSettings, ApiError> {
        self.send(self.authed(self.http.get(format!("{}/api/v1/settings", self.base_url))))
            .await
    }

    pub async fn patch_settings(&self, body: serde_json::Value) -> Result<UserSettings, ApiError> {
        self.send(
            self.authed(
                self.http
                    .patch(format!("{}/api/v1/settings", self.base_url))
                    .json(&body),
            ),
        )
        .await
    }
}
