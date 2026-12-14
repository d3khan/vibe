//! vibe-desktop entry point — Phase 1 GUI wiring (login, chats, chat view,
//! text/image/voice messages, settings theme toggle, WS realtime).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

use slint::Weak;
use vibe_core::api::{ApiClient, ApiError};
use vibe_core::media::audio::VoiceRecorder;
use vibe_core::media::upload::upload_blob;
use vibe_core::models::{AuthResponse, ChatListItem, ContentType, Message};
use vibe_core::theme::{ThemeMode, ThemeProvider};
use vibe_core::ws::{spawn_ws, WsHandle};

slint::include_modules!();

struct Inner {
    client: ApiClient,
    refresh_token: String,
    current_user_id: Option<uuid::Uuid>,
    open_chat_id: Option<uuid::Uuid>,
    chats: HashMap<uuid::Uuid, ChatListItem>,
    recorder: Option<VoiceRecorder>,
    theme: ThemeProvider,
    cache_dir: PathBuf,
    media_dir: PathBuf,
    keys_dir: PathBuf,
    ws_handle: Option<WsHandle>,
}

struct App {
    inner: Arc<Mutex<Inner>>,
    app: Weak<MainWindow>,
}

impl Clone for App {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            app: self.app.clone(),
        }
    }
}

fn app_dirs() -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::var("APPDATA")
        .map(PathBuf::from)
        .or_else(|_| {
            std::env::var("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".config").join("Vibe"))
        })
        .unwrap_or_else(|_| std::env::temp_dir());
    let root = if root.file_name().map(|n| n == "Vibe").unwrap_or(false) {
        root
    } else {
        root.join("Vibe")
    };
    (root.join("cache"), root.join("media"), root.join("keys"))
}

fn chat_title(c: &ChatListItem) -> String {
    if c.is_group {
        c.name.clone().unwrap_or_else(|| "Group".into())
    } else {
        c.peer
            .as_ref()
            .and_then(|p| p.display_name.clone().or(Some(p.username.clone())))
            .unwrap_or_else(|| c.name.clone().unwrap_or_else(|| "Chat".into()))
    }
}

fn map_chats(chats: &[ChatListItem]) -> Vec<ChatItem> {
    let mut items: Vec<ChatItem> = chats
        .iter()
        .map(|c| {
            let title = chat_title(c);
            let initial = title.chars().next().unwrap_or('?').to_string();
            let last = match &c.last_message {
                Some(m) => match m.content_type {
                    ContentType::Text => m.content.clone().unwrap_or_default(),
                    ContentType::Image => "[image]".into(),
                    ContentType::Voice => "[voice]".into(),
                    ContentType::Video => "[video]".into(),
                    other => format!("[{:?}]", other),
                },
                None => "".into(),
            };
            ChatItem {
                id: c.id.to_string().into(),
                title: title.into(),
                initial: initial.into(),
                last: last.into(),
                unread: c.unread_count as i32,
            }
        })
        .collect();
    items.sort_by(|a, b| b.unread.cmp(&a.unread));
    items
}

impl App {
    async fn lock_async(&self) -> tokio::sync::MutexGuard<'_, Inner> {
        self.inner.lock().await
    }

    async fn client_set_tokens(&self, access: &str, refresh: &str) {
        let mut inner = self.lock_async().await;
        inner.client.set_access_token(access.to_string());
        inner.refresh_token = refresh.to_string();
        let _ = std::fs::create_dir_all(&inner.keys_dir);
        let payload = serde_json::json!({ "access_token": access, "refresh_token": refresh });
        let _ = std::fs::write(
            inner.keys_dir.join("tokens.json"),
            serde_json::to_string(&payload).unwrap(),
        );
    }

    async fn login_flow(&self, identifier: String, password: String) -> Result<(), ApiError> {
        let body = serde_json::json!({ "identifier": identifier, "password": password });
        let resp: AuthResponse = self.lock_async().await.client.login(body).await?;
        self.client_set_tokens(&resp.access_token, &resp.refresh_token)
            .await;
        self.bootstrap().await
    }

    async fn register_flow(&self, username: String, password: String) -> Result<(), ApiError> {
        let body = serde_json::json!({ "username": username, "password": password });
        let resp: AuthResponse = self.lock_async().await.client.register(body).await?;
        self.client_set_tokens(&resp.access_token, &resp.refresh_token)
            .await;
        self.bootstrap().await
    }

    async fn bootstrap(&self) -> Result<(), ApiError> {
        let (me, settings, chats) = {
            let inner = self.lock_async().await;
            let me = inner.client.me().await?;
            let settings = inner.client.get_settings().await?;
            let chats = inner.client.list_chats().await?;
            (me, settings, chats)
        };
        {
            let mut inner = self.lock_async().await;
            inner.current_user_id = Some(me.id);
            let theme_mode = ThemeMode::parse(&settings.theme).unwrap_or_default();
            inner.theme.set_mode(theme_mode);
            inner.chats = chats.iter().map(|c| (c.id, c.clone())).collect();
        }
        let app = self.app.clone();
        let theme_str = settings.theme.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let w = app.unwrap();
            w.set_current_user(me.username.into());
            w.set_chats(vec_model(map_chats(&chats)));
            w.set_theme_mode(theme_str.into());
            w.set_busy(false);
            w.set_logged_in(true);
        });
        self.connect_ws().await;
        Ok(())
    }

    async fn restore_session(&self) -> bool {
        let path = {
            let inner = self.lock_async().await;
            inner.keys_dir.join("tokens.json")
        };
        let Ok(data) = std::fs::read_to_string(&path) else {
            return false;
        };
        let Ok(tokens) = serde_json::from_str::<serde_json::Value>(&data) else {
            return false;
        };
        let Some(access) = tokens
            .get("access_token")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
        else {
            return false;
        };
        let Some(refresh) = tokens
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
        else {
            return false;
        };
        let mut inner = self.lock_async().await;
        inner.client.set_access_token(access.clone());
        inner.refresh_token = refresh.clone();
        if let Ok(_) = inner.client.me().await {
            return true;
        }
        match inner.client.refresh(&refresh).await {
            Ok(resp) => {
                inner.client.set_access_token(resp.access_token.clone());
                inner.refresh_token = resp.refresh_token.clone();
                let payload = serde_json::json!({ "access_token": resp.access_token, "refresh_token": resp.refresh_token });
                let _ = std::fs::write(
                    inner.keys_dir.join("tokens.json"),
                    serde_json::to_string(&payload).unwrap(),
                );
                true
            }
            Err(_) => false,
        }
    }

    async fn connect_ws(&self) {
        let url = {
            let inner = self.lock_async().await;
            let Ok(data) = std::fs::read_to_string(inner.keys_dir.join("tokens.json")) else {
                return;
            };
            let Ok(tokens) = serde_json::from_str::<serde_json::Value>(&data) else {
                return;
            };
            let Some(token) = tokens.get("access_token").and_then(|v| v.as_str()) else {
                return;
            };
            inner.client.ws_url(token)
        };
        if url.is_empty() {
            return;
        }
        let app = self.clone();
        let handler = move |text: String| {
            let app = app.clone();
            let _ = slint::spawn_local(async move {
                let _ = app.handle_ws_event(&text).await;
            });
        };
        let handle = spawn_ws(&url, handler);
        self.lock_async().await.ws_handle = Some(handle);
    }

    async fn handle_ws_event(&self, text: &str) -> Result<(), ApiError> {
        let Ok(env) = serde_json::from_str::<serde_json::Value>(text) else {
            return Ok(());
        };
        let etype = env.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let payload = env
            .get("payload")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        if etype == "message_new" {
            let chat_id = payload
                .get("group_id")
                .and_then(|v| v.as_str())
                .and_then(|s| uuid::Uuid::parse_str(s).ok());
            let is_open = chat_id == self.lock_async().await.open_chat_id;
            if let Some(id) = chat_id {
                let handle = self.lock_async().await.ws_handle.clone();
                if let Some(h) = &handle {
                    h.subscribe_chat(&id.to_string());
                }
            }
            if let Some(id) = chat_id.filter(|_| is_open) {
                self.load_messages(id).await?;
            }
            self.refresh_chats().await?;
        }
        Ok(())
    }

    async fn refresh_chats(&self) -> Result<(), ApiError> {
        let chats = { self.lock_async().await.client.list_chats().await? };
        {
            let mut inner = self.lock_async().await;
            inner.chats = chats.iter().map(|c| (c.id, c.clone())).collect();
        }
        let app = self.app.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let w = app.unwrap();
            w.set_chats(vec_model(map_chats(&chats)));
        });
        Ok(())
    }

    async fn load_messages(&self, chat_id: uuid::Uuid) -> Result<(), ApiError> {
        let (me, title) = {
            let mut inner = self.lock_async().await;
            inner.open_chat_id = Some(chat_id);
            (
                inner.current_user_id.expect("logged in"),
                inner
                    .chats
                    .get(&chat_id)
                    .map(chat_title)
                    .unwrap_or_default(),
            )
        };
        let page = {
            self.lock_async()
                .await
                .client
                .list_messages(chat_id, None, 50)
                .await?
        };
        let mut items: Vec<MessageItem> = page
            .items
            .into_iter()
            .rev()
            .map(|m| map_message(&m, me))
            .collect();
        for item in &mut items {
            if item.kind == "image" && !item.image_path.is_empty() {
                if let Some(path) = self.resolve_image(&item.image_path).await {
                    item.image_path = path.to_string_lossy().to_string().into();
                }
            }
        }
        let app = self.app.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let w = app.unwrap();
            w.set_open_chat_id(chat_id.to_string().into());
            w.set_open_chat_title(title.into());
            w.set_messages(vec_model(items));
        });
        Ok(())
    }

    async fn resolve_image(&self, key: &str) -> Option<PathBuf> {
        let safe = key.replace(['/', '\\', ':'], "_");
        let path = {
            let inner = self.lock_async().await;
            inner.cache_dir.join("media").join(&safe)
        };
        if path.exists() {
            return Some(path);
        }
        let presign = {
            let inner = self.lock_async().await;
            inner.client.presign(key, "get", None).await.ok()?
        };
        {
            let inner = self.lock_async().await;
            inner
                .client
                .download_presigned(&presign.url, &path)
                .await
                .ok()?;
        }
        Some(path)
    }

    async fn send_text(&self, chat_id: uuid::Uuid, text: String) -> Result<(), ApiError> {
        let body = serde_json::json!({ "content_type": "text", "content": text });
        self.lock_async()
            .await
            .client
            .send_message(chat_id, body)
            .await?;
        self.load_messages(chat_id).await?;
        Ok(())
    }

    async fn attach_image(&self, chat_id: uuid::Uuid) -> Result<(), ApiError> {
        let path = rfd::FileDialog::new()
            .add_filter("image", &["jpg", "jpeg", "png", "gif", "webp"])
            .pick_file()
            .ok_or(ApiError::Http(
                reqwest::StatusCode::BAD_REQUEST,
                "no file chosen".into(),
            ))?;
        let bytes = std::fs::read(&path).map_err(|e| {
            ApiError::Http(reqwest::StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("bin");
        let content_type = match ext {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "gif" => "image/gif",
            "webp" => "image/webp",
            _ => "application/octet-stream",
        };
        let key = upload_blob(
            &self.lock_async().await.client,
            &format!("chats/{chat_id}"),
            &format!("attach.{ext}"),
            content_type,
            &bytes,
        )
        .await
        .map_err(|e| ApiError::Http(reqwest::StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let meta = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        let body = serde_json::json!({ "content_type": "image", "media_url": key, "media_meta": { "file_name": meta } });
        self.lock_async()
            .await
            .client
            .send_message(chat_id, body)
            .await?;
        self.load_messages(chat_id).await?;
        Ok(())
    }

    async fn toggle_voice(&self, chat_id: uuid::Uuid) -> Result<(), ApiError> {
        let mut inner = self.lock_async().await;
        if inner.recorder.is_some() {
            let mut rec = inner.recorder.take().unwrap();
            drop(inner);
            let wav = match rec.stop() {
                Ok(w) => w,
                Err(e) => {
                    self.set_status(format!("voice stop failed: {e}").into());
                    return Err(ApiError::Http(
                        reqwest::StatusCode::INTERNAL_SERVER_ERROR,
                        e.to_string(),
                    ));
                }
            };
            let key = upload_blob(
                &self.lock_async().await.client,
                &format!("chats/{chat_id}"),
                "voice.wav",
                "audio/wav",
                &wav,
            )
            .await
            .map_err(|e| {
                ApiError::Http(reqwest::StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
            })?;
            let body = serde_json::json!({ "content_type": "voice", "media_url": key });
            self.lock_async()
                .await
                .client
                .send_message(chat_id, body)
                .await?;
            self.load_messages(chat_id).await?;
            let app = self.app.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let w = app.unwrap();
                w.set_recording(false);
            });
            return Ok(());
        }
        let mut rec = VoiceRecorder::new();
        match rec.start() {
            Ok(()) => {
                inner.recorder = Some(rec);
                drop(inner);
                let app = self.app.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let w = app.unwrap();
                    w.set_recording(true);
                    w.set_status("Recording voice note…".into());
                });
            }
            Err(e) => {
                let app = self.app.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let w = app.unwrap();
                    w.set_status(format!("mic unavailable: {e}").into());
                });
            }
        }
        Ok(())
    }

    fn set_status(&self, text: slint::SharedString) {
        let app = self.app.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let w = app.unwrap();
            w.set_status(text);
        });
    }

    async fn logout(&self) -> Result<(), ApiError> {
        let _ = self.lock_async().await.client.logout().await;
        let path = {
            let inner = self.lock_async().await;
            inner.keys_dir.join("tokens.json")
        };
        let _ = std::fs::remove_file(&path);
        let app = self.app.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let w = app.unwrap();
            w.set_logged_in(false);
            w.set_chats(vec_model(Vec::new()));
            w.set_messages(vec_model(Vec::new()));
            w.set_open_chat_id("".into());
            w.set_open_chat_title("".into());
            w.set_draft("".into());
            w.set_status("Logged out".into());
        });
        Ok(())
    }

    async fn set_theme(&self, mode: String) -> Result<(), ApiError> {
        let parsed = ThemeMode::parse(&mode).unwrap_or(ThemeMode::System);
        {
            let mut inner = self.lock_async().await;
            inner.theme.set_mode(parsed);
        }
        let app = self.app.clone();
        let m = mode.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let w = app.unwrap();
            w.set_theme_mode(m.into());
        });
        let body = serde_json::json!({ "theme": mode });
        self.lock_async().await.client.patch_settings(body).await?;
        Ok(())
    }

    async fn new_chat(&self, username: String) -> Result<(), ApiError> {
        let users = self
            .lock_async()
            .await
            .client
            .search_users(&username, 5)
            .await?;
        let me = self.lock_async().await.current_user_id.expect("logged in");
        let target = users.into_iter().find(|u| u.id != me);
        let Some(target) = target else {
            self.set_status("no such user".into());
            return Ok(());
        };
        let body = serde_json::json!({ "type": "dm", "members": [target.id] });
        let row: vibe_core::models::Chat = self.lock_async().await.client.create_chat(body).await?;
        self.refresh_chats().await?;
        let app = self.app.clone();
        let id = row.id.to_string();
        let title = target.username.to_string();
        let _ = slint::invoke_from_event_loop(move || {
            let w = app.unwrap();
            w.set_new_chat_q("".into());
            w.set_open_chat_id(id.into());
            w.set_open_chat_title(title.into());
        });
        self.load_messages(row.id).await?;
        Ok(())
    }
}

fn vec_model<T: 'static + Clone>(v: Vec<T>) -> slint::ModelRc<T> {
    slint::ModelRc::from(std::rc::Rc::new(slint::VecModel::from(v)))
}

fn map_message(m: &Message, me: uuid::Uuid) -> MessageItem {
    // `MessageItem` here is the slint-generated struct from include_modules!().
    let (kind, text, image_path) = match m.content_type {
        ContentType::Text => (
            "text".into(),
            m.content.clone().unwrap_or_default(),
            "".into(),
        ),
        ContentType::Image => (
            "image".into(),
            "[image]".into(),
            m.media_url.clone().unwrap_or_default().into(),
        ),
        ContentType::Voice => ("voice".into(), "[voice note]".into(), "".into()),
        other => (
            format!("{:?}", other).to_lowercase().into(),
            m.content.clone().unwrap_or_default(),
            "".into(),
        ),
    };
    MessageItem {
        id: m.id.to_string().into(),
        mine: m.sender_id == me,
        kind,
        text: text.into(),
        image_path,
        time: m.created_at.format("%H:%M").to_string().into(),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().init();
    let api_base = std::env::var("API_BASE_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let (cache_dir, media_dir, keys_dir) = app_dirs();
    let app = App {
        inner: Arc::new(Mutex::new(Inner {
            client: ApiClient::new(&api_base),
            refresh_token: String::new(),
            current_user_id: None,
            open_chat_id: None,
            chats: HashMap::new(),
            recorder: None,
            theme: ThemeProvider::new(keys_dir.join("theme.txt")),
            cache_dir: cache_dir.clone(),
            media_dir,
            keys_dir,
            ws_handle: None,
        })),
        app: Weak::default(),
    };

    let window = MainWindow::new()?;
    let weak = window.as_weak();
    let app = App {
        app: weak.clone(),
        ..app
    };
    let weak_snapshot = weak.clone();

    let app_snapshot = app.clone();
    window.on_login(move |user, pass| {
        let weak = weak_snapshot.clone();
        let app = app_snapshot.clone();
        let weak = weak.clone();
        let _ = slint::spawn_local(async move {
            let w = weak.unwrap();
            w.set_busy(true);
            w.set_login_error("".into());
            if let Err(e) = app.login_flow(user.to_string(), pass.to_string()).await {
                w.set_busy(false);
                w.set_login_error(e.to_string().into());
            }
        });
    });

    let weak_snapshot = weak.clone();
    let app_snapshot = app.clone();
    window.on_register(move |user, pass| {
        let weak = weak_snapshot.clone();
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            let w = weak.unwrap();
            w.set_busy(true);
            w.set_login_error("".into());
            if let Err(e) = app.register_flow(user.to_string(), pass.to_string()).await {
                w.set_busy(false);
                w.set_login_error(e.to_string().into());
            }
        });
    });

    let app_snapshot = app.clone();
    window.on_open_chat(move |chat_id| {
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            if let Ok(id) = uuid::Uuid::parse_str(&chat_id) {
                let _ = app.load_messages(id).await;
            }
        });
    });

    let app_snapshot = app.clone();
    window.on_send_message(move |chat_id, text| {
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            let Ok(id) = uuid::Uuid::parse_str(&chat_id) else {
                return;
            };
            let _ = app.send_text(id, text.to_string()).await;
        });
    });

    let app_snapshot = app.clone();
    window.on_attach_image(move |chat_id| {
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            let Ok(id) = uuid::Uuid::parse_str(&chat_id) else {
                return;
            };
            let _ = app.attach_image(id).await;
        });
    });

    let app_snapshot = app.clone();
    window.on_toggle_voice(move |chat_id| {
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            let Ok(id) = uuid::Uuid::parse_str(&chat_id) else {
                return;
            };
            let _ = app.toggle_voice(id).await;
        });
    });

    let app_snapshot = app.clone();
    window.on_logout(move || {
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            let _ = app.logout().await;
        });
    });

    let app_snapshot = app.clone();
    window.on_refresh_chats(move || {
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            let _ = app.refresh_chats().await;
        });
    });

    let app_snapshot = app.clone();
    window.on_new_chat(move |username| {
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            let _ = app.new_chat(username.to_string()).await;
        });
    });

    let app_snapshot = app.clone();
    window.on_set_theme(move |mode| {
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            let _ = app.set_theme(mode.to_string()).await;
        });
    });

    let app_snapshot = app.clone();
    window.on_nav(move |v| {
        let app = app_snapshot.clone();
        let _ = slint::spawn_local(async move {
            {
                let mut i = app.lock_async().await;
                i.open_chat_id = None;
            }
            let w = app.app.unwrap();
            w.set_open_chat_id("".into());
            if v == 0 {
                let _ = app.refresh_chats().await;
            }
        });
    });

    if app.restore_session().await {
        if let Err(e) = app.bootstrap().await {
            tracing::warn!(error = %e, "bootstrap failed");
        }
    }

    window.run()?;
    Ok(())
}
