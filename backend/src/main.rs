mod auth;
mod db;
mod handlers;
mod models;
mod state;
mod ws;

// Re-export the pure helpers from the lib crate so that
// `crate::validate_*` / `crate::contains_pii` resolve from the binary's modules.
pub use chat_app::{
    contains_pii, message_expiry_seconds, validate_code_name, validate_community,
    validate_message_text,
};

use axum::routing::{get, post};
use axum::Router;
use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let state = state::AppState::init().await;

    let app = Router::new()
        .route("/health", get(handlers::health))
        .route("/api/config", get(handlers::get_config))
        .route("/api/session", post(handlers::create_session))
        .route(
            "/api/cards",
            get(handlers::list_cards).post(handlers::create_card),
        )
        .route(
            "/api/cards/:id",
            get(handlers::get_card).delete(handlers::delete_card),
        )
        .route("/api/report", post(handlers::create_report))
        .route("/ws", get(ws::websocket_handler))
        .with_state(state);

    let addr: SocketAddr = std::env::var("BIND")
        .unwrap_or_else(|_| "0.0.0.0:8080".to_string())
        .parse()
        .expect("invalid BIND address");

    tracing::info!("listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind");
    axum::serve(listener, app).await.expect("server crashed");
}
