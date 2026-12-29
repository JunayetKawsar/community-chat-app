use crate::db::Database;
use crate::models::*;
use crate::state::SharedState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Json},
};
use serde_json::json;

pub async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok" }))
}

pub async fn get_config(State(state): State<SharedState>) -> impl IntoResponse {
    let communities = vec![
        "gamers".to_string(),
        "anime".to_string(),
        "students".to_string(),
        "doctors".to_string(),
        "teachers".to_string(),
        "general".to_string(),
    ];
    let features = json!({
        "chess": false,
        "ludo": false,
        "photo_unlock": false,
        "push_notifications": false
    });
    let sponsor_slots = vec![
        SponsorSlotInfo { slot_key: "home_banner".to_string(), enabled: false },
        SponsorSlotInfo { slot_key: "feed_card".to_string(), enabled: false },
        SponsorSlotInfo { slot_key: "match_end".to_string(), enabled: false },
    ];
    Json(ConfigResponse {
        communities,
        features,
        sponsor_slots,
    })
}

pub async fn create_session(
    State(state): State<SharedState>,
    Json(req): Json<CreateSessionRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    crate::auth::create_session(State(state), Json(req)).await
}

pub async fn list_cards(State(state): State<SharedState>) -> Result<impl IntoResponse, StatusCode> {
    let mut conn = state.db.pool().get().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let rows = conn
        .query(
            "SELECT id, anon_id, community, template, note, ready_game, expires_at FROM cards WHERE expires_at > NOW() ORDER BY created_at DESC LIMIT 50",
            &[],
        )
        .await
        .map_err(|e| {
            tracing::error!("list_cards failed: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    let mut cards = Vec::new();
    for row in rows {
        cards.push(CardInfo {
            id: row.get(0),
            anon_id: row.get(1),
            community: row.get(2),
            template: row.get(3),
            note: row.get(4),
            ready_game: row.get(5),
            expires_at: row.get(6),
        });
    }
    Ok(Json(cards))
}

pub async fn create_card(
    State(state): State<SharedState>,
    Json(req): Json<CreateCardRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    // Validate community
    let valid = ["gamers", "anime", "students", "doctors", "teachers", "general"];
    if !valid.contains(&req.community.as_str()) {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Validate note length
    if let Some(note) = &req.note {
        if note.len() > 120 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    // TODO: extract anon_id from cookie instead of body
    // For now accept anon_id via cookie — implement cookie extraction in auth
    // Placeholder: require anon_id in template or header (simplified below)
    let anon_id = req
        .template
        .get("anon_id")
        .and_then(|v| v.as_str())
        .ok_or(StatusCode::BAD_REQUEST)?;

    let mut conn = state.db.pool().get().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let now = chrono::Utc::now();
    let expires_at = now + chrono::Duration::hours(72);

    let id: Uuid = conn
        .query_one(
            "INSERT INTO cards (anon_id, community, template, note, ready_game, expires_at) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
            &[
                &anon_id,
                &req.community,
                &req.template,
                &req.note as &dyn postgres_types::Type,
                &req.ready_game as &dyn postgres_types::Type,
                &expires_at,
            ],
        )
        .await
        .map_err(|e| {
            tracing::error!("create_card failed: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?
        .get(0);

    Ok(Json(json!({ "id": id })))
}

pub async fn get_card(
    Path(id): Path<Uuid>,
    State(state): State<SharedState>,
) -> Result<impl IntoResponse, StatusCode> {
    let mut conn = state.db.pool().get().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let row = conn
        .query_opt(
            "SELECT id, anon_id, community, template, note, ready_game, expires_at FROM cards WHERE id = $1 AND expires_at > NOW()",
            &[&id],
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    match row {
        Some(row) => Ok(Json(CardInfo {
            id: row.get(0),
            anon_id: row.get(1),
            community: row.get(2),
            template: row.get(3),
            note: row.get(4),
            ready_game: row.get(5),
            expires_at: row.get(6),
        })),
        None => Err(StatusCode::NOT_FOUND),
    }
}

pub async fn delete_card(
    Path(id): Path<Uuid>,
    State(state): State<SharedState>,
) -> Result<impl IntoResponse, StatusCode> {
    let mut conn = state.db.pool().get().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    conn.execute("DELETE FROM cards WHERE id = $1", &[&id])
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn create_report(
    State(state): State<SharedState>,
    Json(req): Json<CreateReportRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    let mut conn = state.db.pool().get().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    conn.execute(
        "INSERT INTO reports (reporter_hmac, reported_hmac, reason, snapshot, status) VALUES ($1, $2, $3, $4, 'open')",
        &[&"anonymous", &req.target_anon, &req.reason, &req.snapshot as &dyn postgres_types::Type],
    )
    .await
    .map_err(|e| {
        tracing::error!("create_report failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    Ok(Json(json!({ "ok": true })))
}
