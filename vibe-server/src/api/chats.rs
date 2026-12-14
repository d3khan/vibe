//! Chats (MLS groups) + messages (plan Section 5). MLS encryption itself is in crate::mls .

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::{AppError, Page};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow)]
pub struct ChatRow {
    pub id: Uuid,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub is_group: bool,
    pub creator_id: Uuid,
    pub mls_epoch: i64,
    pub settings: serde_json::Value,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateChatBody {
    #[serde(rename = "type")]
    pub chat_type: String, // 'dm' | 'group'
    pub members: Vec<Uuid>,
    pub name: Option<String>,
}

async fn list_chats(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Vec<serde_json::Value>>, AppError> {
    // Enriched chat list for the GUI: members, last message, unread count, and
    // the DM peer's profile (used as the row title for 1:1 chats).
    let rows = sqlx::query(
        "SELECT g.id, g.name, g.avatar_url, g.is_group, g.creator_id, g.mls_epoch, g.settings, g.created_at,
                (SELECT coalesce(jsonb_agg(gm2.user_id ORDER BY gm2.joined_at), '[]'::jsonb)
                   FROM group_members gm2 WHERE gm2.group_id = g.id) AS members,
                (SELECT to_jsonb(m) FROM messages m
                   WHERE m.group_id = g.id AND m.deleted_at IS NULL
                   ORDER BY m.mls_epoch DESC LIMIT 1) AS last_message,
                (SELECT count(*) FROM messages m
                   WHERE m.group_id = g.id AND m.deleted_at IS NULL
                     AND m.sender_id <> $1
                     AND m.mls_epoch > COALESCE(
                           (SELECT max(m2.mls_epoch) FROM messages m2
                              JOIN read_receipts rr ON rr.message_id = m2.id
                             WHERE m2.group_id = g.id AND rr.user_id = $1), 0)) AS unread_count,
                (SELECT jsonb_build_object('id', u.id, 'username', u.username,
                                           'display_name', u.display_name, 'avatar_url', u.avatar_url)
                   FROM group_members gm3 JOIN users u ON u.id = gm3.user_id
                  WHERE gm3.group_id = g.id AND gm3.user_id <> $1
                  ORDER BY gm3.joined_at LIMIT 1) AS peer
          FROM mls_groups g
          JOIN group_members gm ON gm.group_id = g.id
          WHERE gm.user_id = $1
          ORDER BY g.updated_at DESC",
    )
    .bind(user.user_id)
    .fetch_all(&state.pool)
    .await?;
    let mut out = Vec::new();
    for r in rows {
        out.push(serde_json::json!({
            "id": r.get::<Uuid, _>("id"),
            "name": r.get::<Option<String>, _>("name"),
            "avatar_url": r.get::<Option<String>, _>("avatar_url"),
            "is_group": r.get::<bool, _>("is_group"),
            "creator_id": r.get::<Uuid, _>("creator_id"),
            "mls_epoch": r.get::<i64, _>("mls_epoch"),
            "settings": r.get::<serde_json::Value, _>("settings"),
            "created_at": r.get::<chrono::DateTime<chrono::Utc>, _>("created_at"),
            "members": r.get::<serde_json::Value, _>("members"),
            "last_message": r.get::<Option<serde_json::Value>, _>("last_message"),
            "unread_count": r.get::<i64, _>("unread_count"),
            "peer": r.get::<Option<serde_json::Value>, _>("peer"),
        }));
    }
    Ok(Json(out))
}

async fn create_chat(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<CreateChatBody>,
) -> Result<(axum::http::StatusCode, Json<ChatRow>), AppError> {
    let is_group = body.chat_type == "group";
    if !is_group && body.members.len() != 1 {
        return Err(AppError::BadRequest(
            "dm requires exactly 1 other member".into(),
        ));
    }
    // DM idempotency: reuse the existing 1:1 chat between these two users.
    if !is_group {
        let other = body.members[0];
        if let Some(existing) = sqlx::query_scalar::<_, Uuid>(
            "SELECT g.id FROM mls_groups g
              WHERE g.is_group = false
                AND (SELECT count(*) FROM group_members gm WHERE gm.group_id = g.id) = 2
                AND EXISTS (SELECT 1 FROM group_members a WHERE a.group_id = g.id AND a.user_id = $1)
                AND EXISTS (SELECT 1 FROM group_members b WHERE b.group_id = g.id AND b.user_id = $2)
              LIMIT 1",
        )
        .bind(user.user_id)
        .bind(other)
        .fetch_optional(&state.pool)
        .await?
        {
            let row = sqlx::query_as::<_, ChatRow>(
                "SELECT id, name, avatar_url, is_group, creator_id, mls_epoch, settings, created_at FROM mls_groups WHERE id = $1",
            )
            .bind(existing)
            .fetch_one(&state.pool)
            .await?;
            return Ok((axum::http::StatusCode::OK, Json(row)));
        }
    }
    // create real OpenMLS group via crate::mls (feature `mls`); until then store a random
    // group id with epoch 0 so the rest of the pipeline works end-to-end.
    let mls_group_id = crate::mls::create_group_state()?;
    let group_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO mls_groups (id, name, creator_id, is_group, mls_group_id, mls_epoch)
         VALUES ($1, $2, $3, $4, $5, 0)",
    )
    .bind(group_id)
    .bind(if is_group { body.name.clone() } else { None })
    .bind(user.user_id)
    .bind(is_group)
    .bind(&mls_group_id)
    .execute(&state.pool)
    .await?;
    for member in body.members.iter().chain(std::iter::once(&user.user_id)) {
        sqlx::query("INSERT INTO group_members (group_id, user_id, role) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
            .bind(group_id)
            .bind(member)
            .bind(if *member == user.user_id { "admin" } else { "member" })
            .execute(&state.pool)
            .await?;
    }
    let row = sqlx::query_as::<_, ChatRow>(
        "SELECT id, name, avatar_url, is_group, creator_id, mls_epoch, settings, created_at FROM mls_groups WHERE id = $1",
    )
    .bind(group_id)
    .fetch_one(&state.pool)
    .await?;
    Ok((axum::http::StatusCode::CREATED, Json(row)))
}

#[derive(Debug, Deserialize)]
pub struct MessagesQuery {
    before: Option<i64>, // mls_epoch cursor
    limit: Option<i64>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct MessageRow {
    pub id: Uuid,
    pub group_id: Uuid,
    pub sender_id: Uuid,
    pub content_type: String,
    pub content: Option<String>,
    pub media_url: Option<String>,
    pub media_thumb_url: Option<String>,
    pub media_meta: Option<serde_json::Value>,
    pub mls_epoch: i64,
    pub mls_sender_idx: i64,
    pub reply_to: Option<Uuid>,
    pub is_disappearing: bool,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
    pub view_once: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

async fn list_messages(
    State(state): State<AppState>,
    user: AuthUser,
    Path(chat_id): Path<Uuid>,
    Query(q): Query<MessagesQuery>,
) -> Result<Json<Page<MessageRow>>, AppError> {
    ensure_member(&state, user.user_id, chat_id).await?;
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let rows = match q.before {
        Some(before) => sqlx::query_as::<_, MessageRow>(
            "SELECT * FROM messages WHERE group_id = $1 AND deleted_at IS NULL AND mls_epoch < $2
             ORDER BY mls_epoch DESC LIMIT $3",
        )
        .bind(chat_id)
        .bind(before)
        .bind(limit)
        .fetch_all(&state.pool)
        .await?,
        None => {
            sqlx::query_as::<_, MessageRow>(
                "SELECT * FROM messages WHERE group_id = $1 AND deleted_at IS NULL
             ORDER BY mls_epoch DESC LIMIT $2",
            )
            .bind(chat_id)
            .bind(limit)
            .fetch_all(&state.pool)
            .await?
        }
    };
    let next_cursor = rows.last().map(|r| r.mls_epoch.to_string());
    Ok(Json(Page {
        items: rows,
        next_cursor,
    }))
}

#[derive(Debug, Deserialize)]
pub struct SendMessageBody {
    content_type: String,
    content: Option<String>,
    media_url: Option<String>,
    media_thumb_url: Option<String>,
    media_meta: Option<serde_json::Value>,
    reply_to: Option<Uuid>,
}

async fn send_message(
    State(state): State<AppState>,
    user: AuthUser,
    Path(chat_id): Path<Uuid>,
    Json(body): Json<SendMessageBody>,
) -> Result<(axum::http::StatusCode, Json<MessageRow>), AppError> {
    ensure_member(&state, user.user_id, chat_id).await?;
    // encrypt via MLS (crate::mls::encrypt) and store ciphertext; epoch/sender_idx from MLS group state
    let epoch: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(mls_epoch), -1) + 1 FROM messages WHERE group_id = $1",
    )
    .bind(chat_id)
    .fetch_one(&state.pool)
    .await?;
    let msg_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO messages (id, group_id, sender_id, content_type, content, media_url, media_thumb_url, media_meta, mls_epoch, mls_sender_idx, reply_to)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 0, $10)",
    )
    .bind(msg_id)
    .bind(chat_id)
    .bind(user.user_id)
    .bind(&body.content_type)
    .bind(&body.content)
    .bind(&body.media_url)
    .bind(&body.media_thumb_url)
    .bind(&body.media_meta)
    .bind(epoch)
    .bind(body.reply_to)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, MessageRow>("SELECT * FROM messages WHERE id = $1")
        .bind(msg_id)
        .fetch_one(&state.pool)
        .await?;
    // Fan out over the unified WS gateway (plan Section 6)
    crate::ws::broadcast_to_chat(
        &state,
        chat_id,
        "message_new",
        serde_json::to_value(&row).unwrap_or_default(),
    )
    .await;
    // Enqueue push for offline members (plan Section 8 notifications)
    crate::notifications::enqueue_message_push(&state, chat_id, user.user_id, msg_id).await;
    Ok((axum::http::StatusCode::CREATED, Json(row)))
}

async fn ensure_member(state: &AppState, user_id: Uuid, chat_id: Uuid) -> Result<(), AppError> {
    let is_member: Option<(bool,)> =
        sqlx::query_as("SELECT true FROM group_members WHERE group_id = $1 AND user_id = $2")
            .bind(chat_id)
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?;
    if is_member.is_none() {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

// ---- Stubbed per plan phases; each returns 501 "not implemented yet" until its phase lands (see TODO.md) ----

macro_rules! stub {
    ($name:ident, $todo:expr) => {
        async fn $name() -> Result<axum::http::StatusCode, AppError> {
            Err(AppError::NotImplemented($todo.into()))
        }
    };
}

stub!(chat_detail, "not implemented yet");
stub!(patch_chat, "not implemented yet");
stub!(delete_chat, "not implemented yet");
stub!(add_member, "not implemented yet");
stub!(remove_member, "not implemented yet");
stub!(edit_message, "not implemented yet");
stub!(delete_message, "not implemented yet");
stub!(react, "not implemented yet");
stub!(unreact, "not implemented yet");
stub!(mark_read, "not implemented yet");
stub!(forward, "not implemented yet");

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list_chats).post(create_chat))
        .route(
            "/{id}",
            get(chat_detail).patch(patch_chat).delete(delete_chat),
        )
        .route("/{id}/members", post(add_member))
        .route("/{id}/members/{uid}", axum::routing::delete(remove_member))
        .route("/{id}/messages", get(list_messages).post(send_message))
        .route(
            "/messages/{id}",
            axum::routing::patch(edit_message).delete(delete_message),
        )
        .route("/messages/{id}/react", post(react).delete(unreact))
        .route("/messages/{id}/read", post(mark_read))
        .route("/messages/{id}/forward", post(forward))
}
