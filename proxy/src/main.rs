//! ContextFlow backend proxy entrypoint. Implements
//! `backend-proxy-architecture.md §2-4` in Axum.

mod auth;
mod config;
mod contract;
mod handlers;
mod provider;
mod ratelimit;

use std::sync::Arc;

use auth::AuthRegistry;
use config::Config;
use handlers::AppState;
use provider::OpenAiProvider;
use ratelimit::RateLimiter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let cfg = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("config error: {e}");
            std::process::exit(1);
        }
    };

    let rate = RateLimiter::new(cfg.quota_standard, cfg.quota_premium);
    let provider = Arc::new(OpenAiProvider::new(cfg.clone()));

    let state = Arc::new(AppState {
        auth: AuthRegistry::new(),
        rate,
        provider,
    });

    let app = handlers::router(state);

    let bind = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8787".to_string());
    let listener = tokio::net::TcpListener::bind(&bind)
        .await
        .expect("failed to bind");
    tracing::info!("proxy listening on {bind}");
    axum::serve(listener, app).await.expect("server error");
}
