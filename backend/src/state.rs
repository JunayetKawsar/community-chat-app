use crate::db::Database;
use axum::extract::ws::Message;
use dashmap::DashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};
use tokio::time::Instant;
use uuid::Uuid;

pub struct Room {
    pub id: Uuid,
    pub a: String,
    pub b: String,
    pub created_at: Instant,
}

#[derive(Debug, Clone)]
pub struct MatchEntry {
    pub anon_id: String,
    pub community: Option<String>,
    pub region: Option<String>,
    pub joined_at: Instant,
}

#[derive(Debug, Clone)]
pub struct Presence {
    pub anon_id: String,
    pub active: bool,
    pub ready_game: Option<String>,
    pub last_seen: Instant,
}

pub type ConnSender = mpsc::UnboundedSender<Message>;

pub struct AppState {
    pub db: Database,
    pub hmac_secret: Vec<u8>,
    pub rooms: DashMap<Uuid, Arc<Mutex<Room>>>,
    pub match_queue: Mutex<Vec<MatchEntry>>,
    pub presence: DashMap<String, Presence>,
    pub connections: DashMap<String, ConnSender>,
}

impl AppState {
    pub async fn init() -> Arc<Self> {
        let db = Database::connect();
        let hmac_secret = std::env::var("BLOCK_HMAC_SECRET")
            .unwrap_or_else(|_| {
                tracing::warn!("BLOCK_HMAC_SECRET not set — using insecure dev secret");
                "dev-insecure-secret-change-me".to_string()
            })
            .into_bytes();

        Arc::new(AppState {
            db,
            hmac_secret,
            rooms: DashMap::new(),
            match_queue: Mutex::new(Vec::new()),
            presence: DashMap::new(),
            connections: DashMap::new(),
        })
    }

    /// HMAC-SHA256 of an anon_id — the only form stored in `blocks`/`reports`.
    pub fn hmac_block_id(&self, anon_id: &str) -> String {
        use hmac::{Hmac, Mac};
        use sha2::Sha256;
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.hmac_secret)
            .expect("HMAC accepts keys of any length");
        mac.update(anon_id.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    /// Push a frame to a connected user, if online.
    pub fn send_to(&self, anon_id: &str, frame: &Message) {
        if let Some(tx) = self.connections.get(anon_id) {
            let _ = tx.send(frame.clone());
        }
    }

    pub fn is_online(&self, anon_id: &str) -> bool {
        self.connections.contains_key(anon_id)
    }
}

pub type SharedState = Arc<AppState>;
