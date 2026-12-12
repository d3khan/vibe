//! Unified WebSocket gateway (plan Section 6): one connection per session at /api/v1/ws.
//! Envelope: { "type": "event_name", "seq": n, "payload": {...} }

use crate::auth::AuthUser;
use crate::db::AppState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Clone)]
pub struct Hub {
    /// user_id -> connection senders
    users: Arc<RwLock<HashMap<Uuid, Vec<mpsc::UnboundedSender<String>>>>>,
    /// chat_id -> subscribed user_ids
    chat_subs: Arc<RwLock<HashMap<Uuid, HashSet<Uuid>>>>,
    seq: Arc<AtomicU64>,
}

impl Hub {
    pub fn new() -> Self {
        Self {
            users: Arc::new(RwLock::new(HashMap::new())),
            chat_subs: Arc::new(RwLock::new(HashMap::new())),
            seq: Arc::new(AtomicU64::new(1)),
        }
    }

    fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed)
    }

    fn register(&self, user_id: Uuid, tx: mpsc::UnboundedSender<String>) {
        self.users
            .write()
            .unwrap()
            .entry(user_id)
            .or_default()
            .push(tx);
    }

    fn unregister(&self, user_id: Uuid, tx_id: usize) {
        if let Some(v) = self.users.write().unwrap().get_mut(&user_id) {
            if tx_id < v.len() {
                v.remove(tx_id);
            }
            if v.is_empty() {
                self.users.write().unwrap().remove(&user_id);
            }
        }
    }

    pub fn subscribe_chat(&self, user_id: Uuid, chat_id: Uuid) {
        self.chat_subs
            .write()
            .unwrap()
            .entry(chat_id)
            .or_default()
            .insert(user_id);
    }

    pub fn send_to_user(&self, user_id: Uuid, event: &str, payload: serde_json::Value) -> u64 {
        let seq = self.next_seq();
        let msg = serde_json::json!({ "type": event, "seq": seq, "payload": payload }).to_string();
        if let Some(senders) = self.users.read().unwrap().get(&user_id) {
            for tx in senders {
                let _ = tx.send(msg.clone());
            }
        }
        seq
    }

    pub fn send_to_chat(&self, chat_id: Uuid, event: &str, payload: serde_json::Value) {
        let users: Vec<Uuid> = self
            .chat_subs
            .read()
            .unwrap()
            .get(&chat_id)
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default();
        for u in users {
            self.send_to_user(u, event, payload.clone());
        }
    }
}

/// Broadcast a chat event to all members of the chat (looked up from DB).
pub async fn broadcast_to_chat(
    state: &AppState,
    chat_id: Uuid,
    event: &str,
    payload: serde_json::Value,
) {
    let members: Vec<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM group_members WHERE group_id = $1")
            .bind(chat_id)
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default();
    for member in members {
        // make sure the member is subscribed even if they didn't send `subscribe`
        state.hub.subscribe_chat(member, chat_id);
        state.hub.send_to_user(member, event, payload.clone());
    }
}

#[derive(Debug, Deserialize)]
pub struct WsQuery {
    token: String,
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Query(q): Query<WsQuery>,
) -> Result<Response, crate::utils::AppError> {
    // Auth via token in query (plan Section 5: WS /api/v1/calls/connect auth via token in query)
    let claims = state.jwt.verify(&q.token)?;
    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| crate::utils::AppError::Unauthorized("bad sub".into()))?;
    let session_id = Uuid::parse_str(&claims.sid)
        .map_err(|_| crate::utils::AppError::Unauthorized("bad sid".into()))?;
    let _ = AuthUser {
        user_id,
        session_id,
    };
    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state, user_id)))
}

async fn handle_socket(socket: WebSocket, state: AppState, user_id: Uuid) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    state.hub.register(user_id, tx.clone());
    let tx_id = state
        .hub
        .users
        .read()
        .unwrap()
        .get(&user_id)
        .map(|v| v.len() - 1)
        .unwrap_or(0);

    // presence: online
    state.hub.send_to_user(
        user_id,
        "presence",
        serde_json::json!({ "user_id": user_id, "status": "online" }),
    );

    // writer task
    let writer = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_tx.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    // reader loop
    while let Some(Ok(msg)) = ws_rx.next().await {
        match msg {
            Message::Text(text) => {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
                    continue;
                };
                let event = v["type"].as_str().unwrap_or("").to_string();
                let payload = v.get("payload").cloned().unwrap_or(serde_json::Value::Null);
                handle_client_event(&state, user_id, &event, payload).await;
            }
            Message::Ping(p) => {
                let _ = tx.send(serde_json::json!({ "type": "pong", "seq": 0 }).to_string());
                let _ = p;
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    state.hub.unregister(user_id, tx_id);
    state.hub.send_to_user(
        user_id,
        "presence",
        serde_json::json!({ "user_id": user_id, "status": "offline" }),
    );
    writer.abort();
}

async fn handle_client_event(
    state: &AppState,
    user_id: Uuid,
    event: &str,
    payload: serde_json::Value,
) {
    match event {
        "ping" => {
            state
                .hub
                .send_to_user(user_id, "pong", serde_json::json!({}));
        }
        "subscribe" => {
            if let Some(topics) = payload["topics"].as_array() {
                for t in topics {
                    if let Some(id_str) = t.as_str().and_then(|s| s.strip_prefix("chat:")) {
                        if let Ok(id) = Uuid::parse_str(id_str) {
                            state.hub.subscribe_chat(user_id, id);
                        }
                    }
                }
            }
        }
        "typing_start" | "typing_stop" => {
            if let Ok(chat_id) = Uuid::parse_str(payload["chat_id"].as_str().unwrap_or("")) {
                let is_typing = event == "typing_start";
                if is_typing {
                    let _ = sqlx::query(
                        "INSERT INTO typing_indicators (group_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                    )
                    .bind(chat_id)
                    .bind(user_id)
                    .execute(&state.pool)
                    .await;
                } else {
                    let _ = sqlx::query(
                        "DELETE FROM typing_indicators WHERE group_id = $1 AND user_id = $2",
                    )
                    .bind(chat_id)
                    .bind(user_id)
                    .execute(&state.pool)
                    .await;
                }
                broadcast_to_chat(state, chat_id, "typing", serde_json::json!({ "chat_id": chat_id, "user_id": user_id, "is_typing": is_typing })).await;
            }
        }
        "call_offer" | "call_answer" | "call_ice" | "call_end" => {
            // Relay to target user (plan Section 5 signaling)
            if let Ok(target) = Uuid::parse_str(payload["target_user_id"].as_str().unwrap_or("")) {
                let server_event = match event {
                    "call_offer" => "call_incoming",
                    "call_answer" => "call_accepted",
                    "call_ice" => "call_ice",
                    _ => "call_ended",
                };
                let mut p = payload.clone();
                p["from"] = serde_json::Value::String(user_id.to_string());
                state.hub.send_to_user(target, server_event, p);
            }
        }
        "live_viewer_join" => {}
        _ => {
            tracing::debug!(event, "unhandled client event");
        }
    }
}
