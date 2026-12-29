# TRD — Technical Requirements Document

> **প্রজেক্ট:** `[APP_NAME]` — অ্যানোনিমাস কমিউনিটি ইন্ট্রো ও ১-অন-১ চ্যাট (MVP)
> **সংস্করণ:** 1.0
> **তারিখ:** ২৯ ডিসেম্বর ২০২৬
> **সংশ্লিষ্ট:** `PRD.md` (ফিচার), `APP_FLOW.md`, `UI_UX.md`

---

## ১. আর্কিটেকচার (এক নজরে)

```
[ব্রাউজার / PWA]
   │  কুকি: anon_id, theme, lang
   │  ├── HTTPS (স্ট্যাটিক) ──► Cloudflare Pages / belmo.io স্ট্যাটিক
   │  └── WSS (WebSocket) ────► belmo.io — Rust অ্যাপ (512MB)
   │                                 │
   │                                 ├── RAM: লাইভ চ্যাট (৩০মি TTL), প্রেজেন্স, ম্যাচ কিউ
   │                                 └── TLS ──► Supabase Free (PostgreSQL)
   │                                              cards / friendships / blocks / reports
   │
   └── বন্ধুর Supabase = কোল্ড ব্যাকআপ (রাতে pg_dump)
```

**মূল নীতি:**
1. **চ্যাট কখনো স্থায়ী ডাটাবেসে যায় না** — শুধু RAM-এ, ৩০ মিনিট TTL।
2. **শেয়ারড স্থায়ী ডেটা Supabase-এ** (কার্ড/ফ্রেন্ড/ব্লক)।
3. **ডেটা ভাগ করার রাউটার নেই** — একটাই প্রাইমারি DB।
4. **belmo.io রিস্টার্ট হলে শুধু লাইভ চ্যাট হারায়** — কার্ড/ফ্রেন্ড থাকে।

---

## ২. প্রযুক্তি স্ট্যাক

| স্তর | পছন্দ | সংস্করণ/নোট |
| --- | --- | --- |
| OS | **Debian 12 minimal** (GUI নেই) | ব্লু-প্রিন্ট সিদ্ধান্ত |
| ভাষা | **Rust** (Axum + tokio) | 512MB-তে কম RAM |
| WebSocket | `axum::extract::ws` (tokio) | `tokio-tungstenite`-এর উপর |
| DB ড্রাইভার | `tokio-postgres` + `deadpool-postgres` | pool ≤৫ |
| DB | **Supabase Free** (PostgreSQL ১৫) | connection pooler port **6543** |
| সিরিয়ালাইজেশন | **MessagePack** (`rmp-serde`) | JSON-এর চেয়ে ~৪০% ছোট |
| অ্যালোকেটর | **mimalloc** | RSS কম, fragmentation কম |
| ফ্রন্টএন্ড | **Vite + React + TypeScript** | স্ট্যাটিক বিল্ড |
| স্টাইল | CSS variables (ডিজাইন টোকেন) | UI_UX.md থেকে |
| রিভার্স প্রক্সি | **Caddy** (বা Cloudflare Tunnel) | Let's Encrypt অটো |
| প্রসেস ম্যানেজার | **systemd** (`Restart=always`) | Debian-এর নিজস্ব |
| মনিটরিং | `tracing` + journald ক্যাপ | `SystemMaxUse=50M` |

### ২.১ Cargo প্রোফাইল (RAM-অপটিমাইজড)

```toml
[profile.release]
opt-level = "z"
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true
```

**টার্গেট:** `x86_64-unknown-linux-musl` (static বাইনারি)।

### ২.২ RAM বাজেট (৫১২ MB)

| ব্যয় | লক্ষ্য |
| --- | --- |
| Debian minimal + systemd | ৪৫–৬০ MB |
| Rust অ্যাপ (idle) | ৮–১৫ MB |
| প্রতি WebSocket | ১০–১৫ KB (৪KB বাফার) |
| লাইভ মেসেজ (৩০মি) | ৫০০ চ্যাটে ~৫–১০ MB |
| **মোট baseline** | **~৭০–৯০ MB** |
| **Swap** | ১ GB (নিরাপত্তা জাল) |
| **systemd `MemoryMax`** | `450M` |

---

## ৩. ডেটা মডেল

### ৩.১ Supabase (স্থায়ী) — `schema.sql`

```sql
-- ইউজার (কোনো ইমেইল/ফোন নয়)
CREATE TABLE IF NOT EXISTS sessions (
    anon_id      TEXT PRIMARY KEY,
    code_name    TEXT NOT NULL UNIQUE,
    avatar_seed  TEXT NOT NULL,
    color_badge  TEXT NOT NULL DEFAULT 'coral',
    tags         TEXT NOT NULL DEFAULT '[]',
    theme        TEXT NOT NULL DEFAULT 'dark',
    lang         TEXT NOT NULL DEFAULT 'bn',
    is_banned    BOOLEAN NOT NULL DEFAULT FALSE,
    banned_until TIMESTAMPTZ,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- কমিউনিটি কার্ড
CREATE TABLE IF NOT EXISTS cards (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    anon_id      TEXT NOT NULL REFERENCES sessions(anon_id) ON DELETE CASCADE,
    community    TEXT NOT NULL CHECK (community IN ('gamers','anime','students','doctors','teachers','general')),
    template     JSONB NOT NULL,
    note         TEXT CHECK (char_length(note) <= 120),
    ready_game   TEXT CHECK (ready_game IN ('chess','ludo')),
    expires_at   TIMESTAMPTZ NOT NULL, -- সর্বোচ্চ ২৪–৭২ ঘণ্টা
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_cards_community ON cards(community, expires_at);
CREATE INDEX IF NOT EXISTS idx_cards_anon ON cards(anon_id);

-- ফ্রেন্ডশিপ (v1.1)
CREATE TABLE IF NOT EXISTS friendships (
    a_anon_id    TEXT NOT NULL REFERENCES sessions(anon_id) ON DELETE CASCADE,
    b_anon_id    TEXT NOT NULL REFERENCES sessions(anon_id) ON DELETE CASCADE,
    status       TEXT NOT NULL CHECK (status IN ('pending','active','removed')),
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (a_anon_id, b_anon_id),
    CHECK (a_anon_id < b_anon_id)
);

-- ব্লক (HMAC স্থায়ী আইডি)
CREATE TABLE IF NOT EXISTS blocks (
    blocker_hmac TEXT NOT NULL,
    blocked_hmac TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_hmac, blocked_hmac)
);

-- রিপোর্ট (শুধু স্ন্যাপশট — পূর্ণ চ্যাট ইতিহাস নয়)
CREATE TABLE IF NOT EXISTS reports (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    reporter_hmac TEXT NOT NULL,
    reported_hmac TEXT NOT NULL,
    reason        TEXT NOT NULL,
    snapshot      TEXT, -- up to 5 recent messages
    status        TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','reviewed','closed')),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    purge_after   TIMESTAMPTZ NOT NULL DEFAULT now() + INTERVAL '60 days'
);

-- স্পনসর স্লট
CREATE TABLE IF NOT EXISTS sponsor_slots (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slot_key   TEXT NOT NULL UNIQUE,
    title      TEXT NOT NULL,
    image_url  TEXT,
    link_url   TEXT NOT NULL,
    community  TEXT,
    enabled    BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

### ৩.২ belmo.io RAM (ক্ষণস্থায়ী — প্রসেস মেমোরি)

```rust
struct Room {
    id:        RoomId,
    a:         ConnId,
    b:         ConnId,
    messages:  VecDeque<Msg>,       // প্রতিটি Msg-এ expires_at = sent + 30m
    game:      Option<GameState>,   // v1.1
    created:   Instant,
}

struct Presence {
    anon_id:    String,
    active:     bool,               // 60–120s TTL
    ready_game: Option<GameKind>,
    last_seen:  Instant,
}

// ম্যাচ কিউ: per-community VecDeque + টাইমস্ট্যাম্প (TTL ৩০s)
```

**Sweeper:** প্রতি **৩০ সেকেন্ডে** একটি টাস্ক —
1. `expires_at < now` মেসেজ ডিলিট → `msg.expired` ইভেন্ট।
2. `last_seen` > ১২০s প্রেজেন্স ডিলিট।
3. >৬০s পুরনো ম্যাচ-কিউ এন্ট্রি ডিলিট।

---

## ৪. WebSocket প্রোটোকল

**ট্রান্সপোর্ট:** `wss://<host>/ws` — MessagePack বাইনারি ফ্রেম।
সব ফ্রেম: `{ "t": "<type>", ... }`

### ৪.১ ক্লায়েন্ট → সার্ভার

| `t` | পেলোড | বর্ণনা |
| --- | --- | --- |
| `hello` | `anon_id?`, `code_name?`, `theme`, `lang` | সেশন শুরু (কুকি থাকলে `anon_id`) |
| `presence.update` | `active`, `ready_game?` | ৩০s হার্টবিট |
| `match.join` | `community?`, `vibe?`, `region?` | র‍্যান্ডম ম্যাচ কিউতে যোগ |
| `match.cancel` | — | কিউ থেকে বের |
| `intro.request` | `card_id`, `starter?` | কার্ড থেকে ইন্ট্রো |
| `intro.respond` | `req_id`, `accept\|decline\|block` | প্রাপকের উত্তর |
| `msg.send` | `room_id`, `client_msg_id`, `text`, `reply_to?` | মেসেজ |
| `reaction.add` | `room_id`, `msg_id`, `emoji` | allowlist `👍❤️😂` |
| `room.next` | `room_id` | পরের মানুষের খোঁজ |
| `room.leave` | `room_id` | → তাৎক্ষণিক purge |
| `report` | `room_id?`, `target_anon?`, `reason`, `snapshot` | রিপোর্ট |
| `block` | `target_anon` | স্থায়ী ব্লক |

### ৪.২ সার্ভার → ক্লায়েন্ট

| `t` | পেলোড |
| --- | --- |
| `hello.ok` | `anon_id`, `code_name`, `avatar_seed`, `color_badge`, `tags`, `theme`, `lang` |
| `presence` | `{anon_id, active, ready_game}` |
| `match.found` | `room_id`, `partner: {code_name, avatar_seed, color_badge, tags}`, `shared_tags[]` |
| `match.searching` | `elapsed` |
| `intro.incoming` | `req_id`, `from_card`, `starter`, `expires_in` |
| `msg` | `id`, `from`, `text`, `sent_at`, `expires_at`, `reply_to?` |
| `msg.expired` | `msg_id` |
| `room.ended` | `reason` — `next\|leave\|block\|report\|timeout\|partner_offline` |
| `partner.status` | `online: bool` |
| `error` | `code`, `message` — `RECIPIENT_OFFLINE`, `RATE_LIMITED`, `ROOM_GONE`, `BANNED`, `INVALID_MSG` |

### ৪.৩ offline ব্লক (গুরুত্বপূর্ণ)

`msg.send`-এ সার্ভার প্রাপকের **লাইভ রুম-সেশন** দেখে:
```rust
if !rooms.has_live_conn(room_id, partner_id) {
    return Err(Error::RecipientOffline);   // কোড: RECIPIENT_OFFLINE
}
```
কিছুই সেভ/কিউ হয় না। প্রাপক grace-এ ফিরলে `partner.status {online:true}` → ক্লায়েন্ট ইনপুট চালু।

---

## ৫. HTTP API (REST — স্ট্যাটিক/সেটআপ কাজে)

| মেথড | পাথ | কাজ |
| --- | --- | --- |
| `GET` | `/health` | `{status:"ok"}` |
| `GET` | `/api/config` | কমিউনিটি তালিকা, ফিচার-ফ্ল্যাগ, স্পনসর on/off |
| `POST` | `/api/session` | কুকি থেকে বা নতুন `anon_id` ইস্যু (Set-Cookie) |
| `GET` | `/api/cards?community=&region=&tag=` | কার্ড তালিকা (শুধু অনলাইন/grace) |
| `POST` | `/api/cards` | কার্ড তৈরি (PII ফিল্টার) |
| `PATCH` | `/api/cards/:id` | এডিট (মালিক) |
| `DELETE` | `/api/cards/:id` | ডিলিট |
| `GET` | `/api/me/card` | নিজের কার্ড |
| `GET` | `/api/sponsors?slot=` | সক্রিয় স্পনসর (enabled হলে) |
| `POST` | `/api/report` | রিপোর্ট (WS-এর ব্যাকআপ) |

**কোনো অ্যাডমিন HTTP রুট নেই MVP-তে** — অ্যাডমিন কাজ ডেটাবেসে সরাসরি।

---

## ৬. PII ও কনটেন্ট ফিল্টার

**সার্ভার-সাইডে বাধ্যতামূলক** (Code Name, note, card template):

| প্যাটার্ন | কাজ |
| --- | --- |
| `\\+?8801[3-9]\\d{8}`, `01[3-9]\\d{8}` | BD ফোন → ব্লক |
| `[\\w.+-]+@[\\w-]+\\.[\\w.]+` | ইমেইল → ব্লক |
| `(facebook|fb|instagram|ig|telegram|tg|whatsapp|snapchat|discord)\\s*[:@/]` | সোশ্যাল হ্যান্ডেল → ব্লক |
| বয়স ইঙ্গিত (`class \\d`, `school`, `SSC`, `HSC 2\\d`) | ১৮+ সতর্ক/ব্লক |
| দৈর্ঘ্য | code_name ≤ 20, note ≤ 120 |

**profanity/abuse:** বাংলা+বাংলিশ কীওয়ার্ড লিস্ট (ধাপে ধাপে) → Soft Warning → Cooldown → Ban।

---

## ৭. সিকিউরিটি

| বিষয় | বাস্তবায়ন |
| --- | --- |
| সেশন | কুকি `anon_id` (`HttpOnly`, `Secure`, `SameSite=Lax`, ৯০ দিন) |
| ব্লক আইডি | `HMAC-SHA256(secret, anon_id)` — DB-তে raw নয় |
| রেট-লিমিট | প্রতি কানেকশনে মেসেজ/সেকেন্ড ≤ ২; প্রতি IP নতুন সেশন/মিনিট ≤ ১০ |
| WS ফ্রেম সাইজ | ≤ ৮ KB (এর বেশি → `INVALID_MSG`) |
| WS origin | allowlist (নিজের ডোমেইন) |
| CORS | শুধু নিজের অরিজিন |
| হেডার | `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `CSP` |
| RLS | Supabase-এ RLS চালু; **service key শুধু belmo.io ব্যাকএন্ডে** |
| লগ | চ্যাট টেক্সট কখনো লগ নয় |
| Ban | `is_banned` + `banned_until`; WS-এ `BANNED` |

---

## ৮. ডিপ্লয়

```bash
# Debian 12 minimal-এ
apt install -y ca-certificates caddy
# Rust বাইনারি
cargo build --release --target x86_64-unknown-linux-musl
scp target/x86_64-unknown-linux-musl/release/app /srv/app/

# systemd
cat >/etc/systemd/system/chat.service <<'EOF'
[Unit]
Description=chat app
After=network.target

[Service]
ExecStart=/srv/app/app
WorkingDirectory=/srv/app
EnvironmentFile=/srv/app/.env
Restart=always
RestartSec=2
MemoryMax=450M
LimitNOFILE=8192
User=chat
Group=chat

[Install]
WantedBy=multi-user.target
EOF

# swap
fallocate -l 1G /swapfile && chmod 600 /swapfile
mkswap /swapfile && swapon /swapfile
```

**`.env`:**
```
DATABASE_URL=postgres://[EMAIL_1]:6543/postgres
BLOCK_HMAC_SECRET=<32+ bytes>
ALLOWED_ORIGIN=https://<domain>
BIND=0.0.0.0:8080
```

**journald ক্যাপ:** `/etc/systemd/journald.conf` → `SystemMaxUse=50M`

---

## ৯. টেস্ট প্ল্যান

| টেস্ট | ক্রাইটেরিয়া |
| --- | --- |
| TTL | প্রতি মেসেজ ঠিক ৩০ মিনিটে WS + ক্লায়েন্ট দুই জায়গায় মুছে |
| Room purge | `next`/`leave`/`block`/`report`-এ সাথে সাথে ০ মেসেজ |
| Offline block | প্রাপক বিচ্ছিন্ন → `RECIPIENT_OFFLINE`, কোনো কিউ নেই |
| Concurrency | ৩০০ কানেকশনে ডাবল-ম্যাচ/সেলফ-ম্যাচ ০ |
| PII | ফোন/ইমেইল/হ্যান্ডেল → রিজেক্ট |
| Load | ৩০০ সেশন, msgs/sec মাপা; RAM ≤ ৪৫০ MB |
| Restart | রিস্টার্টে কার্ড/ফ্রেন্ড থাকে, লাইভ চ্যাট যায় |
| RLS | anon key দিয়ে সরাসরি লেখা ব্যর্থ |

---

## ১০. যা এখনো খোলা

- [ ] অ্যাপের নাম ও ডোমেইন
- [ ] belmo.io-তে Debian টেমপ্লেট উপলব্ধ কি না
- [ ] Cloudflare Pages বনাম belmo.io থেকে স্ট্যাটিক
- [ ] Supabase region (সিঙ্গাপুর = BD-র কাছাকাছি)
