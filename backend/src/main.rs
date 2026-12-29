mod auth;
mod db;
mod handlers;
mod models;
mod state;
mod ws;

use axum::{
    routing::{get, post},
    Router,
};
use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let state = state::AppState::init().await;

    // HTTP routes (admin / config / cards / session)
    let app = Router::new()
        .route("/health", get(handlers::health))
        .route("/api/config", get(handlers::get_config))
        .route("/api/session", post(handlers::create_session))
        .route("/api/cards", get(handlers::list_cards).post(handlers::create_card))
        .route("/api/cards/:id", get(handlers::get_card).delete(handlers::delete_card))
        .route("/api/report", post(handlers::create_report))
        .route("/ws", axum::routing::get(ws::websocket_handler))
        .with_state(state);

    let addr: SocketAddr = "0.0.0.0:8080".parse().unwrap();
    tracing::info!("listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
