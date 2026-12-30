#![allow(dead_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---------- Session ----------
#[derive(Deserialize)]
pub struct CreateSessionRequest {
    pub code_name: Option<String>,
}

#[derive(Serialize)]
pub struct CreateSessionResponse {
    pub anon_id: String,
    pub code_name: String,
    pub avatar_seed: String,
    pub color_badge: String,
    pub tags: Vec<String>,
    pub theme: String,
    pub lang: String,
}

// ---------- Card ----------
#[derive(Deserialize)]
pub struct CreateCardRequest {
    pub community: String,
    pub template: Option<serde_json::Value>,
    pub note: Option<String>,
    pub ready_game: Option<String>,
}

#[derive(Serialize)]
pub struct CardInfo {
    pub id: Uuid,
    pub anon_id: String,
    pub community: String,
    pub template: serde_json::Value,
    pub note: Option<String>,
    pub ready_game: Option<String>,
    pub expires_at: DateTime<Utc>,
}

// ---------- Report ----------
#[derive(Deserialize)]
pub struct CreateReportRequest {
    pub room_id: Option<Uuid>,
    pub target_anon: Option<String>,
    pub reason: String,
    pub snapshot: Option<String>,
}

// ---------- Config ----------
#[derive(Serialize)]
pub struct ConfigResponse {
    pub communities: Vec<String>,
    pub features: serde_json::Value,
    pub sponsor_slots: Vec<SponsorSlotInfo>,
}

#[derive(Serialize)]
pub struct SponsorSlotInfo {
    pub slot_key: String,
    pub enabled: bool,
}

// ---------- Error ----------
#[derive(Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}
