use crate::auth;
use crate::models::*;
use crate::state::SharedState;
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header::COOKIE, header::SET_COOKIE, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Json},
};
use serde_json::json;
use uuid::Uuid;

const COOKIE_MAX_AGE: i64 = 60 * 60 * 24 * 90; // 90 days

fn session_cookie(anon_id: &str) -> String {
    format!(
        "anon_id={}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age={}",
        anon_id, COOKIE_MAX_AGE
    )
}

pub async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok" }))
}

pub async fn get_config(State(_state): State<SharedState>) -> impl IntoResponse {
    Json(ConfigResponse {
        communities: ["gamers", "anime", "students", "doctors", "teachers", "general"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        features: json!({
            "chess": false,
            "ludo": false,
            "photo_unlock": false,
            "push_notifications": false
        }),
        sponsor_slots: ["home_banner", "feed_card", "match_end"]
            .iter()
            .map(|s| SponsorSlotInfo {
                slot_key: s.to_string(),
                enabled: false,
            })
            .collect(),
    })
}

/// Create (or return) an anonymous session. Sets the `anon_id` cookie.
pub async fn create_session(
    State(state): State<SharedState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, StatusCode> {
    let conn = state
        .db
        .pool()
        .get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Already has a session? Return the existing one.
    if let Some(cookie) = headers.get(COOKIE).and_then(|v| v.to_str().ok()) {
        if let Some(anon_id) = auth::cookie_anon_id(cookie) {
            let row = conn
                .query_opt(
                    "SELECT anon_id, code_name, avatar_seed, color_badge, theme, lang
                     FROM sessions WHERE anon_id = $1 AND is_banned = FALSE",
                    &[&anon_id],
                )
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            if let Some(r) = row {
                let user = CreateSessionResponse {
                    anon_id: r.get(0),
                    code_name: r.get(1),
                    avatar_seed: r.get(2),
                    color_badge: r.get(3),
                    tags: Vec::new(),
                    theme: r.get(4),
                    lang: r.get(5),
                };
                let mut response = Json(json!({ "ok": true, "user": user })).into_response();
                return Ok(response);
            }
        }
    }

    // New session. Body is optional.
    let requested = serde_json::from_slice::<CreateSessionRequest>(&body)
        .ok()
        .and_then(|b| b.code_name)
        .filter(|s| !s.trim().is_empty());

    let code_name = match requested {
        Some(name) => {
            if crate::validate_code_name(&name).is_err() {
                return Err(StatusCode::BAD_REQUEST);
            }
            name
        }
        None => auth::gen_code_name(),
    };

    let anon_id = auth::gen_anon_id();
    let avatar_seed = auth::gen_avatar_seed();

    conn.execute(
        "INSERT INTO sessions (anon_id, code_name, avatar_seed, color_badge, tags, theme, lang)
         VALUES ($1, $2, $3, 'coral', '[]', 'dark', 'bn')",
        &[&anon_id, &code_name, &avatar_seed],
    )
    .await
    .map_err(|e| {
        tracing::error!("session insert failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let user = CreateSessionResponse {
        anon_id: anon_id.clone(),
        code_name,
        avatar_seed,
        color_badge: "coral".into(),
        tags: Vec::new(),
        theme: "dark".into(),
        lang: "bn".into(),
    };

    let mut response = Json(json!({ "ok": true, "user": user })).into_response();
    response.headers_mut().insert(
        SET_COOKIE,
        session_cookie(&anon_id).parse::<HeaderValue>().unwrap(),
    );
    Ok(response)
}

pub async fn list_cards(State(state): State<SharedState>) -> Result<impl IntoResponse, StatusCode> {
    let conn = state
        .db
        .pool()
        .get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let rows = conn
        .query(
            "SELECT c.id, c.anon_id, s.code_name, s.avatar_seed, s.color_badge,
                    c.community, c.template, c.note, c.ready_game
             FROM cards c
             JOIN sessions s ON s.anon_id = c.anon_id
             WHERE c.expires_at > NOW() AND s.is_banned = FALSE
             ORDER BY c.created_at DESC
             LIMIT 50",
            &[],
        )
        .await
        .map_err(|e| {
            tracing::error!("list_cards failed: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    let cards: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<_, Uuid>(0),
                "anon_id": r.get::<_, String>(1),
                "code_name": r.get::<_, String>(2),
                "avatar_seed": r.get::<_, String>(3),
                "color_badge": r.get::<_, String>(4),
                "community": r.get::<_, String>(5),
                "template": r.get::<_, serde_json::Value>(6),
                "note": r.get::<_, Option<String>>(7),
                "ready_game": r.get::<_, Option<String>>(8),
            })
        })
        .collect();

    Ok(Json(cards))
}

pub async fn create_card(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<CreateCardRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    if !crate::validate_community(&req.community) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if let Some(note) = &req.note {
        if note.chars().count() > 120 || crate::contains_pii(note) {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    if let Some(g) = &req.ready_game {
        if g != "chess" && g != "ludo" {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let anon_id = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(auth::cookie_anon_id)
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let template = req.template.unwrap_or_else(|| json!({}));
    let conn = state
        .db
        .pool()
        .get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let row = conn
        .query_one(
            "INSERT INTO cards (anon_id, community, template, note, ready_game, expires_at)
             VALUES ($1, $2, $3, $4, $5, NOW() + INTERVAL '72 hours')
             RETURNING id",
            &[&anon_id, &req.community, &template, &req.note, &req.ready_game],
        )
        .await
        .map_err(|e| {
            tracing::error!("create_card failed: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    let id: Uuid = row.get(0);
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn get_card(
    State(state): State<SharedState>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, StatusCode> {
    let conn = state
        .db
        .pool()
        .get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let row = conn
        .query_opt(
            "SELECT c.id, c.anon_id, s.code_name, c.community, c.template, c.note,
                    c.ready_game, c.expires_at
             FROM cards c
             JOIN sessions s ON s.anon_id = c.anon_id
             WHERE c.id = $1 AND c.expires_at > NOW()",
            &[&id],
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    match row {
        Some(r) => Ok(Json(json!({
            "id": r.get::<_, Uuid>(0),
            "anon_id": r.get::<_, String>(1),
            "code_name": r.get::<_, String>(2),
            "community": r.get::<_, String>(3),
            "template": r.get::<_, serde_json::Value>(4),
            "note": r.get::<_, Option<String>>(5),
            "ready_game": r.get::<_, Option<String>>(6),
            "expires_at": r.get::<_, chrono::DateTime<chrono::Utc>>(7),
        }))),
        None => Err(StatusCode::NOT_FOUND),
    }
}

pub async fn delete_card(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, StatusCode> {
    let anon_id = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(auth::cookie_anon_id)
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let conn = state
        .db
        .pool()
        .get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let affected = conn
        .execute(
            "DELETE FROM cards WHERE id = $1 AND anon_id = $2",
            &[&id, &anon_id],
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if affected == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn create_report(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<CreateReportRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    let reporter = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(auth::cookie_anon_id)
        .unwrap_or_else(|| "anonymous".into());

    let reporter_hmac = state.hmac_block_id(&reporter);
    let reported_hmac = state.hmac_block_id(req.target_anon.as_deref().unwrap_or("unknown"));

    let conn = state
        .db
        .pool()
        .get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    conn.execute(
        "INSERT INTO reports (reporter_hmac, reported_hmac, reason, snapshot, status)
         VALUES ($1, $2, $3, $4, 'open')",
        &[&reporter_hmac, &reported_hmac, &req.reason, &req.snapshot],
    )
    .await
    .map_err(|e| {
        tracing::error!("create_report failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(json!({ "ok": true })))
}
