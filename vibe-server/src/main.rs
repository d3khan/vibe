//! vibe-server entry point: axum router, middleware stack, graceful shutdown (plan Section 8).

// Scaffold: many module functions are phase-gated stubs and intentionally unused until their phase lands (see TODO.md).
#![allow(dead_code)]

mod api;
mod auth;
mod calls;
mod config;
mod db;
mod feed;
mod live;
mod media;
mod mls;
mod moderation;
mod notifications;
mod premium;
mod search;
mod transcode;
mod utils;
mod wallpaper;
mod ws;

use axum::Router;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,vibe_server=debug".into()),
        )
        .json()
        .init();

    let config = config::Config::from_env()?;
    tracing::info!(port = config.server_port, "starting vibe-server");

    let state = db::build_state(&config).await?;
    db::run_migrations(&state).await?;

    // Background workers (plan Section 8)
    tokio::spawn(notifications::run_push_queue_worker(state.clone()));
    tokio::spawn(transcode::run_transcode_worker(state.clone()));

    let cors_origins: Vec<axum::http::HeaderValue> = config
        .cors_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();

    // Middleware stack — order matters (plan Section 8):
    // 1. TraceLayer 2. CorsLayer 3. CompressionLayer 4. RateLimit 5. Auth (per-route extractor)
    // 6. Session check (in AuthUser) 7. BodyLimit
    let app = Router::new()
        .nest("/api/v1", api::api_routes())
        .route("/health", axum::routing::get(|| async { "ok" }))
        .layer(TraceLayer::new_for_http())
        .layer(
            CorsLayer::new()
                .allow_origin(AllowOrigin::list(cors_origins))
                .allow_methods([
                    axum::http::Method::GET,
                    axum::http::Method::POST,
                    axum::http::Method::PATCH,
                    axum::http::Method::DELETE,
                ])
                .allow_headers(tower_http::cors::Any),
        )
        .layer(CompressionLayer::new())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            utils::rate_limit_middleware,
        ))
        .layer(RequestBodyLimitLayer::new(10 * 1024 * 1024)) // 10 MB JSON; multipart upload routes raise their own limit
        .with_state(state);

    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], config.server_port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
