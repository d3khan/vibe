//! WebSocket gateway client (plan Section 6). Feature `ws`.
//! Connects to `/api/v1/ws?token=<access>`, auto-reconnects with backoff,
//! and delivers raw JSON event envelopes to a callback (the UI layer parses them).

use futures_util::{SinkExt, StreamExt};
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct WsHandle {
    tx: broadcast::Sender<String>,
}

impl WsHandle {
    pub fn send(&self, event: &str, payload: serde_json::Value) {
        let _ = self
            .tx
            .send(serde_json::json!({ "type": event, "payload": payload }).to_string());
    }

    pub fn subscribe_chat(&self, chat_id: &str) {
        self.send(
            "subscribe",
            serde_json::json!({ "topics": [format!("chat:{}", chat_id)] }),
        );
    }

    pub fn typing(&self, chat_id: &str, is_typing: bool) {
        self.send(
            if is_typing {
                "typing_start"
            } else {
                "typing_stop"
            },
            serde_json::json!({ "chat_id": chat_id }),
        );
    }

    pub fn ping(&self) {
        self.send("ping", serde_json::json!({}));
    }
}

/// Spawn the WS reader/writer with auto-reconnect. `on_event` receives each
/// server envelope as raw JSON text and must be cheap + thread-safe (the UI
/// layer typically forwards it via `slint::invoke_from_event_loop`).
pub fn spawn_ws(ws_url: &str, on_event: impl Fn(String) + Send + 'static) -> WsHandle {
    let (bcast_tx, _bcast_rx) = broadcast::channel::<String>(16);
    let handle_tx = bcast_tx.clone();
    let url = ws_url.to_string();
    tokio::spawn(async move {
        let mut backoff_secs = 1u64;
        loop {
            match tokio_tungstenite::connect_async(&url).await {
                Ok((ws_stream, _resp)) => {
                    backoff_secs = 1;
                    let mut rx = bcast_tx.subscribe();
                    let (mut write, mut read) = ws_stream.split();
                    'connected: loop {
                        tokio::select! {
                            Some(msg) = read.next() => {
                                match msg {
                                    Ok(tokio_tungstenite::tungstenite::Message::Text(t)) => {
                                        on_event(t.to_string())
                                    }
                                    Ok(tokio_tungstenite::tungstenite::Message::Close(_)) => break 'connected,
                                    Err(_) => break 'connected,
                                    _ => {}
                                }
                            }
                            Ok(msg) = rx.recv() => {
                                if write
                                    .send(tokio_tungstenite::tungstenite::Message::Text(msg.into()))
                                    .await
                                    .is_err()
                                {
                                    break 'connected;
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "ws connect failed; retrying");
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(backoff_secs)).await;
            backoff_secs = (backoff_secs * 2).min(30);
        }
    });
    WsHandle { tx: handle_tx }
}
