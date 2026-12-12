//! vibe-desktop entry point (plan Section 7): Slint window + vibe-core wiring.

use vibe_core::api::ApiClient;

slint::include_modules!();

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    // API_BASE_URL from env/config file (see vibe-server/.env.example)
    let api_base = std::env::var("API_BASE_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let _client = ApiClient::new(&api_base);

    let app = MainWindow::new()?;
    app.on_login(|user, pass| {
        tracing::info!(%user, "login callback — call ApiClient::login, store tokens, unlock");
        let _ = pass;
    });
    app.run()?;
    Ok(())
}
