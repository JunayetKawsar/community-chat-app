use crate::models::{CreateSessionRequest, CreateSessionResponse};
use crate::state::SharedState;
use axum::{
    extract::State,
    http::{header::SET_COOKIE, StatusCode},
    response::{IntoResponse, Json},
};
use getrandom::getrandom;
use serde_json::json;

const ADJECTIVES: &[&str] = &[
    "Swift", "Cool", "Silent", "Brave", "Happy", "Mystic", "Crimson", "Ocean",
    "Golden", "Wild", "Calm", "Neon", "Bright", "Quiet", "Bold", "Rusty",
];
const NOUNS: &[&str] = &[
    "Ninja", "Panda", "Tiger", "Falcon", "Ghost", "Wolf", "Dragon", "Eagle",
    "Knight", "Shadow", "Fox", "Bear", "Lion", "Cobra", "Hawk", "Puma",
];

fn contains_pii(text: &str) -> bool {
    let lower = text.to_lowercase();
    // BD phone
    if lower.contains("01") || lower.contains("8801") { return true; }
    // email
    if lower.contains('@') { return true; }
    // social handles
    for pat in ["facebook", "instagram", "telegram", "whatsapp", "snapchat", "discord", "t.me", "ig ", "fb "] {
        if lower.contains(pat) { return true; }
    }
    // long numeric IDs
    let digits: String = lower.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 8 { return true; }
    false
}

fn gen_code_name() -> String {
    let mut buf = [0u8; 4];
    getrandom(&mut buf).ok();
    let adj = ADJECTIVES[usize::from(buf[0]) % ADJECTIVES.len()];
    let noun = NOUNS[usize::from(buf[1]) % NOUNS.len()];
    let num = 10 + (usize::from(buf[2]) % 90);
    format!("{}_{}_{}", adj, noun, num)
}

pub fn gen_avatar_seed() -> String {
    let mut buf = [0u8; 16];
    getrandom(&mut buf).ok();
    hex::encode(buf)
}

pub fn gen_anon_id() -> String {
    let mut buf = [0u8; 16];
    getrandom(&mut buf).ok();
    hex::encode(buf)
}

pub async fn create_session(
    State(state): State<SharedState>,
    Json(req): Json<CreateSessionRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    let anon_id = gen_anon_id();
    let code_name = req.code_name.unwrap_or_else(gen_code_name);

    // validate code_name (no PII, length)
    if code_name.len() > 20 || code_name.is_empty() || contains_pii(&code_name) {
        return Err(StatusCode::BAD_REQUEST);
    }

    // insert into sessions
    let avatar_seed = gen_avatar_seed();
    let color_badge = "coral".to_string();
    let tags = "[]".to_string(); // JSON array stored as TEXT
    let theme = "dark".to_string();
    let lang = "bn".to_string();

    let mut conn = state
        .db
        .pool()
        .get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    conn.execute(
        "INSERT INTO sessions (anon_id, code_name, avatar_seed, color_badge, tags, theme, lang) VALUES ($1, $2, $3, $4, $5, $6, $7)",
        &[&anon_id, &code_name, &avatar_seed, &color_badge, &tags, &theme, &lang],
    )
    .await
    .map_err(|e| {
        tracing::error!("session insert failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let resp = CreateSessionResponse {
        anon_id: anon_id.clone(),
        code_name,
        avatar_seed,
        color_badge,
        tags: Vec::new(),
        theme,
        lang,
    };

    let cookie = format!(
        "anon_id={}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=7776000",
        anon_id
    );

    Ok((
        [(SET_COOKIE, cookie)],
        Json(json!({ "ok": true, "user": resp })),
    ))
        .into_response()
}
