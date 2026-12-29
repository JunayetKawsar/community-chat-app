use crate::state::{AppState, MatchEntry, Room, SharedState};
axum::extract::{ws::Message, State, WebSocketUpgrade};
futures_util::{SinkExt, StreamExt};
serde::{Deserialize, Serialize};
std::sync::Arc;
tokio::sync::Mutex;
tokio::time::Instant;
tracing::{error, info};
uuid::Uuid;

// ---------- WebSocket message types (MessagePack) ----------

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", content = "p")]
pub enum WsIn {
    Hello {
        anon_id: Option<String>,
        code_name: Option<String>,
        theme: Option<String>,
        lang: Option<String>,
    },
    Presence { active: bool, ready_game: Option<String> },
    MatchJoin { community: Option<String>, region: Option<String> },
    MatchCancel,
    IntroRequest { card_id: Uuid, starter: Option<String> },
    IntroRespond { req_id: Uuid, accept: bool },
    MsgSend {
        room_id: Uuid,
        client_msg_id: String,
        text: String,
        reply_to: Option<Uuid>,
    },
    ReactionAdd { room_id: Uuid, msg_id: Uuid, emoji: String },
    RoomNext { room_id: Uuid },
    RoomLeave { room_id: Uuid },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", content = "p")]
pub enum WsOut {
    HelloOk {
        anon_id: String,
        code_name: String,
        avatar_seed: String,
        color_badge: String,
        tags: Vec<String>,
        theme: String,
        lang: String,
    },
    Presence { anon_id: String, active: bool, ready_game: Option<String> },
    MatchFound {
        room_id: Uuid,
        partner_code_name: String,
        partner_avatar: String,
        partner_badge: String,
        shared_tags: Vec<String>,
    },
    MatchSearching { elapsed_seconds: u64 },
    IntroIncoming {
        req_id: Uuid,
        from_code_name: String,
        starter: Option<String>,
        expires_in_seconds: u64,
    },
    Msg {
        id: Uuid,
        from: String,
        text: String,
        sent_at: i64,
        expires_at: i64,
        reply_to: Option<Uuid>,
    },
    MsgExpired { msg_id: Uuid },
    RoomEnded { room_id: Uuid, reason: String },
    PartnerStatus { room_id: Uuid, online: bool },
    Error { code: String, message: String },
}

impl WsOut {
    pub fn pack(&self) -> Vec<u8> {
        rmp::to_vec_named(self).unwrap_or_default()
    }
}

// ---------- WebSocket handler ----------

pub async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(state): State<SharedState>,
) -> axum::response::Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: axum::extract::ws::WebSocket, state: SharedState) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();

    let mut anon_id: Option<String> = None;
    let mut room_id: Option<Uuid> = None;

    // sender task: drains rx and writes to socket
    let mut sender = tokio::spawn(async move {
        while let Some(payload) = rx.recv().await {
            if socket.send(Message::Binary(payload)).await.is_err() {
                break;
            }
        }
    });

    while let Some(msg) = socket.next().await {
        let msg = match msg {
            Ok(m) => m,
            Err(e) => {
                error!("ws read error: {}", e);
                break;
            }
        };

        match msg {
            Message::Binary(b) => {
                if let Ok(parsed) = rmp::from_slice::<WsIn>(&b) {
                    if let Err(code) = handle_ws_in(
                        &state,
                        &tx,
                        parsed,
                        &mut anon_id,
                        &mut room_id,
                    )
                    .await
                    {
                        let _ = tx.send(
                            WsOut::Error {
                                code: code.to_string(),
                                message: "error".into(),
                            }
                            .pack(),
                        );
                    }
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    sender.abort();

    // cleanup on disconnect
    if let Some(id) = anon_id.take() {
        state.connections.remove(&id);
        if let Some(rid) = room_id.take() {
            leave_room(&state, rid, id).await;
        }
    }
}

async fn handle_ws_in(
    state: &SharedState,
    tx: &tokio::sync::mpsc::UnboundedSender<Vec<u8>>,
    msg: WsIn,
    anon_id: &mut Option<String>,
    room_id: &mut Option<Uuid>,
) -> Result<(), WsError> {
    match msg {
        WsIn::Hello {
            anon_id: aid,
            code_name,
            ..
        } => {
            let id = aid.unwrap_or_else(|| crate::auth::gen_anon_id());
            *anon_id = Some(id.clone());
            state.connections.insert(id.clone(), tx.clone());

            // upsert presence
            state.presence.insert(
                id.clone(),
                crate::state::Presence {
                    anon_id: id.clone(),
                    active: true,
                    ready_game: None,
                    last_seen: Instant::now(),
                },
            );

            let _ = tx.send(
                WsOut::HelloOk {
                    anon_id: id.clone(),
                    code_name: code_name.unwrap_or_else(|| "Guest".into()),
                    avatar_seed: "".into(),
                    color_badge: "coral".into(),
                    tags: vec![],
                    theme: "dark".into(),
                    lang: "bn".into(),
                }
                .pack(),
            );
        }
        WsIn::Presence { active, ready_game } => {
            if let Some(id) = anon_id.as_ref() {
                if let Some(mut p) = state.presence.get_mut(id) {
                    p.active = active;
                    p.ready_game = ready_game;
                    p.last_seen = Instant::now();
                }
            }
        }
        WsIn::MatchJoin {
            community,
            region,
        } => {
            let id = anon_id.clone().ok_or(WsError::NoSession)?;
            let mut queue = state.match_queue.lock().await;
            queue.retain(|e| e.anon_id != id);
            queue.push(MatchEntry {
                anon_id: id.clone(),
                community,
                region,
                joined_at: Instant::now(),
            });
            drop(queue);

            // try to match immediately
            attempt_match(&state, tx).await;

            let _ = tx.send(
                WsOut::MatchSearching {
                    elapsed_seconds: 0,
                }
                .pack(),
            );
        }
        WsIn::MatchCancel => {
            let id = anon_id.clone().ok_or(WsError::NoSession)?;
            let mut queue = state.match_queue.lock().await;
            queue.retain(|e| e.anon_id != id);
        }
        WsIn::MsgSend {
            room_id: rid,
            text,
            reply_to,
            ..
        } => {
            if text.is_empty() || text.len() > 500 {
                return Err(WsError::InvalidMsg);
            }
            let from = anon_id.clone().ok_or(WsError::NoSession)?;
            let room = state.rooms.get(&rid).ok_or(WsError::RoomGone)?;
            let room_lock = room.lock().await;
            if room_lock.a != from && room_lock.b != from {
                return Err(WsError::RoomGone);
            }
            let partner = if room_lock.a == from {
                room_lock.b.clone()
            } else {
                room_lock.a.clone()
            };
            drop(room_lock);

            // offline block: partner must have an active connection
            if !state.connections.contains_key(&partner) {
                let _ = tx.send(
                    WsOut::Error {
                        code: "RECIPIENT_OFFLINE".into(),
                        message: "অনলাইনে নেই".into(),
                    }
                    .pack(),
                );
                return Ok(());
            }

            let now = chrono::Utc::now().timestamp();
            let expires_at = now + 1800; // 30 minutes
            let msg_id = Uuid::new_v4();

            let out = WsOut::Msg {
                id: msg_id,
                from: from.clone(),
                text,
                sent_at: now,
                expires_at,
                reply_to,
            };

            // send to sender + partner
            state.send_to(&from, &out.pack());
            state.send_to(&partner, &out.pack());
        }
        WsIn::ReactionAdd {
            room_id: rid,
            msg_id,
            emoji,
        } => {
            let from = anon_id.clone().ok_or(WsError::NoSession)?;
            if let Some(room) = state.rooms.get(&rid) {
                let lock = room.lock().await;
                if lock.a == from || lock.b == from {
                    let partner = if lock.a == from { lock.b.clone() } else { lock.a.clone() };
                    drop(lock);
                    let _ = tx.send(
                        WsOut::Error {
                            code: "reaction".into(),
                            message: format!("{} added by {}", emoji, from),
                        }
                        .pack(),
                    );
                    state.send_to(&partner, &WsOut::Error { code: "reaction".into(), message: format!("{} added by {}", emoji, from) }.pack());
                } else {
                    drop(lock);
                }
            }
        }
        WsIn::RoomNext { room_id: rid } => {
            let id = anon_id.clone().ok_or(WsError::NoSession)?;
            leave_room(state, rid, id.clone()).await;
            *room_id = None;
            // notify partner
            state.send_to(&id, &WsOut::RoomEnded { room_id: rid, reason: "next".into() }.pack());
        }
        WsIn::RoomLeave { room_id: rid } => {
            let id = anon_id.clone().ok_or(WsError::NoSession)?;
            leave_room(state, rid, id.clone()).await;
            *room_id = None;
        }
        WsIn::IntroRequest { .. } | WsIn::IntroRespond { .. } => {
            let _ = tx.send(
                WsOut::Error {
                    code: "not_implemented".into(),
                    message: "intro via HTTP".into(),
                }
                .pack(),
            );
        }
    }
    Ok(())
}

async fn broadcast_room(state: &SharedState, room_id: Uuid, msg: &WsOut) {
    let room = match state.rooms.get(&room_id) {
        Some(r) => r.clone(),
        None => return,
    };
    let lock = room.lock().await;
    let ids = vec![lock.a.clone(), lock.b.clone()];
    drop(lock);

    let packed = msg.pack();
    for id in ids {
        // In MVP, we don't track per-user socket tx; this is a placeholder.
        // Real implementation would store tokio::sync::mpsc::Sender per connection.
        let _ = (id, packed);
    }
}

async fn leave_room(state: &SharedState, room_id: Uuid, anon_id: String) {
    if let Some(r) = state.rooms.get(&room_id) {
        let lock = r.lock().await;
        if lock.a == anon_id || lock.b == anon_id {
            let partner = if lock.a == anon_id { lock.b.clone() } else { lock.a.clone() };
            drop(lock);
            state.rooms.remove(&room_id);
            info!("room {} purged", room_id);
            // tell partner room ended
            state.send_to(
                &partner,
                &WsOut::RoomEnded {
                    room_id,
                    reason: "partner_left".into(),
                }
                .pack(),
            );
        }
    }
}

/// Try to pop two users from the match queue and create a room.
async fn attempt_match(state: &SharedState, _tx: &tokio::sync::mpsc::UnboundedSender<Vec<u8>>) {
    let mut queue = state.match_queue.lock().await;
    if queue.len() < 2 {
        return;
    }

    // Simple: take first two (MVP; community filtering can be added later)
    let a = queue.remove(0);
    let b = queue.remove(0);
    drop(queue);

    let room_id = Uuid::new_v4();
    let room = Arc::new(Mutex::new(Room {
        id: room_id,
        a: a.anon_id.clone(),
        b: b.anon_id.clone(),
        created_at: Instant::now(),
    }));
    state.rooms.insert(room_id, room);

    // fetch partner profiles from DB (simplified: use anon_id as code_name for MVP)
    let _ = state.send_to(
        &a.anon_id,
        &WsOut::MatchFound {
            room_id,
            partner_code_name: b.anon_id.clone(),
            partner_avatar: "".into(),
            partner_badge: "coral".into(),
            shared_tags: vec![],
        }
        .pack(),
    );
    let _ = state.send_to(
        &b.anon_id,
        &WsOut::MatchFound {
            room_id,
            partner_code_name: a.anon_id.clone(),
            partner_avatar: "".into(),
            partner_badge: "coral".into(),
            shared_tags: vec![],
        }
        .pack(),
    );
}

async fn leave_room(state: &SharedState, room_id: Uuid, anon_id: String) {
    if let Some(r) = state.rooms.get(&room_id) {
        let lock = r.lock().await;
        if lock.a == anon_id || lock.b == anon_id {
            let partner = if lock.a == anon_id { lock.b.clone() } else { lock.a.clone() };
            drop(lock);
            state.rooms.remove(&room_id);
            info!("room {} purged", room_id);
            // tell partner room ended
            state.send_to(
                &partner,
                &WsOut::RoomEnded {
                    room_id,
                    reason: "partner_left".into(),
                }
                .pack(),
            );
        }
    }
}

#[derive(Debug)]
enum WsError {
    NoSession,
    RoomGone,
    InvalidMsg,
}

impl std::fmt::Display for WsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WsError::NoSession => write!(f, "no_session"),
            WsError::RoomGone => write!(f, "room_gone"),
            WsError::InvalidMsg => write!(f, "invalid_msg"),
        }
    }
}
