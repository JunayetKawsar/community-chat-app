use crate::state::{MatchEntry, Room, SharedState};
use axum::extract::{ws::Message, State, WebSocketUpgrade};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};
use tokio::time::Instant;
use tracing::{error, info};
use uuid::Uuid;

// ---------- Protocol ----------

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", content = "p")]
pub enum WsIn {
    #[serde(rename = "hello")]
    Hello {
        anon_id: Option<String>,
        code_name: Option<String>,
        theme: Option<String>,
        lang: Option<String>,
    },
    #[serde(rename = "presence")]
    Presence {
        active: bool,
        ready_game: Option<String>,
    },
    #[serde(rename = "matchJoin")]
    MatchJoin {
        community: Option<String>,
        region: Option<String>,
    },
    #[serde(rename = "matchCancel")]
    MatchCancel,
    #[serde(rename = "msgSend")]
    MsgSend {
        room_id: Uuid,
        client_msg_id: String,
        text: String,
        reply_to: Option<Uuid>,
    },
    #[serde(rename = "reactionAdd")]
    ReactionAdd {
        room_id: Uuid,
        msg_id: Uuid,
        emoji: String,
    },
    #[serde(rename = "roomNext")]
    RoomNext { room_id: Uuid },
    #[serde(rename = "roomLeave")]
    RoomLeave { room_id: Uuid },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", content = "p")]
pub enum WsOut {
    #[serde(rename = "helloOk")]
    HelloOk {
        anon_id: String,
        code_name: String,
        avatar_seed: String,
        color_badge: String,
        tags: Vec<String>,
        theme: String,
        lang: String,
    },
    #[serde(rename = "presence")]
    Presence {
        anon_id: String,
        active: bool,
        ready_game: Option<String>,
    },
    #[serde(rename = "matchFound")]
    MatchFound {
        room_id: Uuid,
        partner_code_name: String,
        partner_avatar: String,
        partner_badge: String,
        shared_tags: Vec<String>,
    },
    #[serde(rename = "matchSearching")]
    MatchSearching { elapsed_seconds: u64 },
    #[serde(rename = "msg")]
    Msg {
        id: Uuid,
        from: String,
        text: String,
        sent_at: i64,
        expires_at: i64,
        reply_to: Option<Uuid>,
    },
    #[serde(rename = "msgExpired")]
    MsgExpired { msg_id: Uuid },
    #[serde(rename = "roomEnded")]
    RoomEnded { room_id: Uuid, reason: String },
    #[serde(rename = "partnerStatus")]
    PartnerStatus { room_id: Uuid, online: bool },
    #[serde(rename = "error")]
    Error { code: String, message: String },
}

impl WsOut {
    pub fn json(&self) -> Message {
        Message::Text(serde_json::to_string(self).unwrap_or_else(|_| "{}".into()))
    }
}

// ---------- Handler ----------

pub async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(state): State<SharedState>,
) -> axum::response::Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: axum::extract::ws::WebSocket, state: SharedState) {
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();

    let mut send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if sink.send(msg).await.is_err() {
                break;
            }
        }
    });

    let mut anon_id: Option<String> = None;
    let mut room_id: Option<Uuid> = None;

    while let Some(msg) = stream.next().await {
        let msg = match msg {
            Ok(m) => m,
            Err(e) => {
                error!("ws read error: {}", e);
                break;
            }
        };

        let parsed: Option<WsIn> = match msg {
            Message::Text(t) => serde_json::from_str(&t).ok(),
            Message::Binary(b) => serde_json::from_slice(&b)
                .ok()
                .or_else(|| rmp_serde::from_slice(&b).ok()),
            Message::Close(_) => break,
            _ => None,
        };

        let Some(parsed) = parsed else { continue };

        if let Err(code) = handle_ws_in(&state, &tx, parsed, &mut anon_id, &mut room_id).await {
            let _ = tx.send(
                WsOut::Error {
                    code: code.to_string(),
                    message: "error".into(),
                }
                .json(),
            );
        }
    }

    send_task.abort();

    if let Some(id) = anon_id.take() {
        state.connections.remove(&id);
        state.presence.remove(&id);
        if let Some(rid) = room_id.take() {
            close_room(&state, rid, id).await;
        }
    }
}

async fn handle_ws_in(
    state: &SharedState,
    tx: &mpsc::UnboundedSender<Message>,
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
            let id = aid.unwrap_or_else(crate::auth::gen_anon_id);
            *anon_id = Some(id.clone());
            state.connections.insert(id.clone(), tx.clone());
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
                    anon_id: id,
                    code_name: code_name.unwrap_or_else(|| "Guest".into()),
                    avatar_seed: String::new(),
                    color_badge: "coral".into(),
                    tags: vec![],
                    theme: "dark".into(),
                    lang: "bn".into(),
                }
                .json(),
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

        WsIn::MatchJoin { community, region } => {
            let id = anon_id.clone().ok_or(WsError::NoSession)?;

            let _ = tx.send(WsOut::MatchSearching { elapsed_seconds: 0 }.json());

            {
                let mut queue = state.match_queue.lock().await;
                queue.retain(|e| e.anon_id != id);
                queue.push(MatchEntry {
                    anon_id: id.clone(),
                    community,
                    region,
                    joined_at: Instant::now(),
                });
            }

            try_match(state).await;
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
            if !crate::validate_message_text(&text) {
                return Err(WsError::InvalidMsg);
            }
            let from = anon_id.clone().ok_or(WsError::NoSession)?;

            let partner = {
                let room = state.rooms.get(&rid).ok_or(WsError::RoomGone)?;
                let lock = room.lock().await;
                if lock.a != from && lock.b != from {
                    return Err(WsError::RoomGone);
                }
                if lock.a == from {
                    lock.b.clone()
                } else {
                    lock.a.clone()
                }
            };

            // Offline block: the partner must have a live connection.
            if !state.is_online(&partner) {
                let _ = tx.send(
                    WsOut::Error {
                        code: "RECIPIENT_OFFLINE".into(),
                        message: "তিনি এখন অফলাইনে আছেন; অনলাইনে এলে মেসেজ দিন।".into(),
                    }
                    .json(),
                );
                return Ok(());
            }

            let now = chrono::Utc::now().timestamp();
            let out = WsOut::Msg {
                id: Uuid::new_v4(),
                from: from.clone(),
                text,
                sent_at: now,
                expires_at: now + crate::message_expiry_seconds(),
                reply_to,
            };

            // Relay only — nothing is stored server-side.
            let frame = out.json();
            state.send_to(&from, &frame);
            state.send_to(&partner, &frame);
        }

        WsIn::ReactionAdd {
            room_id: rid, emoji, ..
        } => {
            let from = anon_id.clone().ok_or(WsError::NoSession)?;
            if let Some(room) = state.rooms.get(&rid) {
                let partner = {
                    let lock = room.lock().await;
                    if lock.a != from && lock.b != from {
                        return Err(WsError::RoomGone);
                    }
                    if lock.a == from {
                        lock.b.clone()
                    } else {
                        lock.a.clone()
                    }
                };
                let frame = WsOut::Error {
                    code: "reaction".into(),
                    message: format!("{} {}", emoji, from),
                }
                .json();
                state.send_to(&partner, &frame);
            }
        }

        WsIn::RoomNext { room_id: rid } | WsIn::RoomLeave { room_id: rid } => {
            let id = anon_id.clone().ok_or(WsError::NoSession)?;
            close_room(state, rid, id).await;
            *room_id = None;
        }
    }
    Ok(())
}

/// Pop two waiting users and open a room for them.
async fn try_match(state: &SharedState) {
    let pair = {
        let mut queue = state.match_queue.lock().await;
        if queue.len() < 2 {
            return;
        }
        let a = queue.remove(0);
        let b = queue.remove(0);
        Some((a, b))
    };

    let Some((a, b)) = pair else { return };
    if a.anon_id == b.anon_id {
        return;
    }

    let room_id = Uuid::new_v4();
    state.rooms.insert(
        room_id,
        Arc::new(Mutex::new(Room {
            id: room_id,
            a: a.anon_id.clone(),
            b: b.anon_id.clone(),
            created_at: Instant::now(),
        })),
    );
    info!("room {} opened", room_id);

    state.send_to(
        &a.anon_id,
        &WsOut::MatchFound {
            room_id,
            partner_code_name: b.anon_id.clone(),
            partner_avatar: String::new(),
            partner_badge: "coral".into(),
            shared_tags: vec![],
        }
        .json(),
    );
    state.send_to(
        &b.anon_id,
        &WsOut::MatchFound {
            room_id,
            partner_code_name: a.anon_id.clone(),
            partner_avatar: String::new(),
            partner_badge: "coral".into(),
            shared_tags: vec![],
        }
        .json(),
    );
}

/// End a room for both sides and purge everything about it.
async fn close_room(state: &SharedState, room_id: Uuid, anon_id: String) {
    let partner = {
        let Some(room) = state.rooms.get(&room_id) else { return };
        let lock = room.lock().await;
        if lock.a != anon_id && lock.b != anon_id {
            return;
        }
        if lock.a == anon_id {
            lock.b.clone()
        } else {
            lock.a.clone()
        }
    };

    state.rooms.remove(&room_id);
    info!("room {} purged", room_id);

    let frame = WsOut::RoomEnded {
        room_id,
        reason: "partner_left".into(),
    }
    .json();
    state.send_to(&partner, &frame);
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
