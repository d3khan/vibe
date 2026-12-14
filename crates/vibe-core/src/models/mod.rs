//! Shared types mirroring the DB schema (plan Section 4) and API (Section 5).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub email_verified: bool,
    pub phone_verified: bool,
    pub created_at: DateTime<Utc>,
    pub is_premium: bool,
    pub premium_expires: Option<DateTime<Utc>>,
    pub last_seen: Option<DateTime<Utc>>,
    pub status_text: Option<String>,
    pub app_lock_enabled: bool,
    pub biometric_enabled: bool,
    pub emergency_contact_1: Option<Uuid>,
    pub emergency_contact_2: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicProfile {
    pub id: Uuid,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status_text: Option<String>,
    pub last_seen: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub user_id: Uuid,
    pub device_name: Option<String>,
    pub device_type: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

/// Matches `AuthPayload` in vibe-server/src/auth/mod.rs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub user_id: Uuid,
    pub session_id: Uuid,
}

/// Paginated list envelope (`Page<T>` in vibe-server/src/utils/mod.rs).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chat {
    pub id: Uuid,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub is_group: bool,
    pub creator_id: Uuid,
    pub mls_epoch: i64,
    pub settings: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

/// Other member of a DM, as returned inside `ChatListItem.peer`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatPeer {
    pub id: Uuid,
    pub username: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
}

/// One row of `GET /api/v1/chats` (enriched server-side: members, last message, unread, DM peer).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatListItem {
    pub id: Uuid,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub is_group: bool,
    pub creator_id: Uuid,
    pub mls_epoch: i64,
    pub settings: serde_json::Value,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub members: Vec<Uuid>,
    #[serde(default)]
    pub last_message: Option<Message>,
    #[serde(default)]
    pub unread_count: i64,
    #[serde(default)]
    pub peer: Option<ChatPeer>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Text,
    Image,
    Video,
    Voice,
    File,
    Sticker,
    Location,
    Contact,
    CallLog,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    pub group_id: Uuid,
    pub sender_id: Uuid,
    pub content_type: ContentType,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub media_url: Option<String>,
    #[serde(default)]
    pub media_thumb_url: Option<String>,
    #[serde(default)]
    pub media_meta: Option<serde_json::Value>,
    pub mls_epoch: i64,
    pub mls_sender_idx: i64,
    #[serde(default)]
    pub reply_to: Option<Uuid>,
    #[serde(default)]
    pub forwarded_from: Option<Uuid>,
    #[serde(default)]
    pub is_disappearing: bool,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub view_once: bool,
    #[serde(default)]
    pub edited_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub deleted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Post {
    pub id: Uuid,
    pub author_id: Uuid,
    pub caption: Option<String>,
    pub media_url: String,
    pub media_thumb_url: Option<String>,
    pub media_meta: Option<serde_json::Value>,
    pub watermark_applied: bool,
    pub visibility: String,
    pub allow_comments: bool,
    pub allow_shares: bool,
    pub location: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostDetail {
    pub post: Post,
    pub like_count: i64,
    pub comment_count: i64,
    pub liked_by_me: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostComment {
    pub id: Uuid,
    pub post_id: Uuid,
    pub author_id: Uuid,
    pub content: String,
    pub parent_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Story {
    pub id: Uuid,
    pub author_id: Uuid,
    pub media_url: String,
    pub media_thumb_url: Option<String>,
    pub media_meta: Option<serde_json::Value>,
    pub caption: Option<String>,
    pub viewers: Vec<Uuid>,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperCodec {
    H264,
    Hevc,
    Av1,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Wallpaper {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: Option<String>,
    pub source_url: Option<String>,
    pub normalized_url: String,
    pub thumb_url: Option<String>,
    pub codec: WallpaperCodec,
    pub duration_sec: Option<f32>,
    pub loop_count: i32,
    pub is_default: bool,
    pub is_premium: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSettings {
    pub user_id: Uuid,
    pub theme: String,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub font_scale: Option<f32>,
    pub animations_enabled: bool,
    pub sounds_enabled: bool,
    pub wallpaper_id: Option<Uuid>,
    pub wallpaper_paused: bool,
    pub feed_algorithm: String,
    pub notification_prefs: serde_json::Value,
    pub privacy_prefs: serde_json::Value,
    pub custom_emoji: serde_json::Value,
    pub blocked_users: Vec<Uuid>,
    pub muted_users: Vec<Uuid>,
    pub muted_keywords: Vec<String>,
    pub data_saver: bool,
    pub language: String,
}

/// Envelope for the unified WebSocket gateway (plan Section 6).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsEnvelope<T = serde_json::Value> {
    #[serde(rename = "type")]
    pub event_type: String,
    pub seq: u64,
    pub payload: T,
}
