//! vibe-core: platform-agnostic business logic (no Slint, no tokio).
//! Shared by vibe-desktop, vibe-android, vibe-web and vibe-server.

pub mod api;
pub mod crypto;
pub mod media;
pub mod mls;
pub mod models;
pub mod sync;
pub mod theme;
#[cfg(feature = "ws")]
pub mod ws;
