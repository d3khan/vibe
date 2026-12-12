//! sqlx pools (pooled URL for the app, direct/unpooled for migrations) + AppState (plan Section 8).

use crate::auth::JwtKeys;
use crate::config::Config;
use crate::notifications::Mailer;
use crate::utils::RateLimiter;
use crate::ws::Hub;
use object_store::aws::{AmazonS3, AmazonS3Builder};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub pool_unpooled: Option<PgPool>,
    pub config: Config,
    pub hub: Arc<Hub>,
    pub r2: Arc<AmazonS3>,
    pub rate: RateLimiter,
    pub jwt: JwtKeys,
    pub mailer: Mailer,
}

pub async fn build_state(config: &Config) -> anyhow::Result<AppState> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await?;
    let pool_unpooled = if config.database_url_unpooled.is_empty() {
        None
    } else {
        Some(
            PgPoolOptions::new()
                .max_connections(2)
                .connect(&config.database_url_unpooled)
                .await?,
        )
    };

    let r2 = Arc::new(
        AmazonS3Builder::new()
            .with_bucket_name(&config.r2_bucket)
            .with_region("auto")
            .with_endpoint(format!(
                "https://{}.r2.cloudflarestorage.com",
                config.r2_account_id
            ))
            .with_access_key_id(&config.r2_access_key_id)
            .with_secret_access_key(&config.r2_secret_access_key)
            .with_allow_http(false)
            .build()?,
    );

    let jwt = JwtKeys::load(config)?;
    let mailer = Mailer::new(config);

    Ok(AppState {
        pool,
        pool_unpooled,
        config: config.clone(),
        hub: Arc::new(Hub::new()),
        r2,
        rate: RateLimiter::new(),
        jwt,
        mailer,
    })
}

/// Run with the DIRECT (unpooled) Neon URL, per plan Section 10.
pub async fn run_migrations(state: &AppState) -> anyhow::Result<()> {
    let pool = state.pool_unpooled.as_ref().unwrap_or(&state.pool);
    sqlx::migrate!("./migrations").run(pool).await?;
    tracing::info!("migrations applied");
    Ok(())
}
