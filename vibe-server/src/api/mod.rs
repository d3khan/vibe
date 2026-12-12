//! REST surface (plan Section 5). Mounted at /api/v1.

pub mod calls;
pub mod chats;
pub mod feed;
pub mod live;
pub mod media;
pub mod posts;
pub mod premium;
pub mod search;
pub mod settings;
pub mod stories;
pub mod users;
pub mod wallpapers;
pub mod webhooks;

use crate::db::AppState;
use axum::Router;

pub fn api_routes() -> Router<AppState> {
    Router::new()
        .nest("/auth", crate::auth::routes())
        .nest("/users", users::routes())
        .nest("/chats", chats::routes())
        .nest("/posts", posts::routes())
        .nest("/stories", stories::routes())
        .nest("/wallpapers", wallpapers::routes())
        .nest("/premium", premium::routes())
        .nest("/settings", settings::routes())
        .nest("/feed", feed::routes())
        .nest("/search", search::routes())
        .nest("/calls", calls::routes())
        .nest("/live", live::routes())
        .nest("/media", media::routes())
        .nest("/webhooks", webhooks::routes())
        .route("/ws", axum::routing::get(crate::ws::ws_handler))
}
