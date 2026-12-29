-- Supabase Free PostgreSQL schema (MVP v1.0)
-- Run this in Supabase SQL Editor

-- 1. Sessions (anonymous users, no email/phone)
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

-- 2. Community intro cards
CREATE TABLE IF NOT EXISTS cards (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    anon_id      TEXT NOT NULL REFERENCES sessions(anon_id) ON DELETE CASCADE,
    community    TEXT NOT NULL CHECK (community IN ('gamers','anime','students','doctors','teachers','general')),
    template     JSONB NOT NULL,
    note         TEXT CHECK (char_length(note) <= 120),
    ready_game   TEXT CHECK (ready_game IN ('chess','ludo')),
    expires_at   TIMESTAMPTZ NOT NULL, -- max 24-72 hours
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_cards_community ON cards(community, expires_at);
CREATE INDEX IF NOT EXISTS idx_cards_anon ON cards(anon_id);

-- 3. Friendships (v1.1)
CREATE TABLE IF NOT EXISTS friendships (
    a_anon_id    TEXT NOT NULL REFERENCES sessions(anon_id) ON DELETE CASCADE,
    b_anon_id    TEXT NOT NULL REFERENCES sessions(anon_id) ON DELETE CASCADE,
    status       TEXT NOT NULL CHECK (status IN ('pending','active','removed')),
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (a_anon_id, b_anon_id),
    CHECK (a_anon_id < b_anon_id)
);

-- 4. Blocks (HMAC permanent block IDs stored)
CREATE TABLE IF NOT EXISTS blocks (
    blocker_hmac TEXT NOT NULL,
    blocked_hmac TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_hmac, blocked_hmac)
);

-- 5. Reports (text snapshot only - not full chat history)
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

-- 6. Sponsor slots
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

-- Row Level Security (RLS)
ALTER TABLE sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE cards ENABLE ROW LEVEL SECURITY;
ALTER TABLE friendships ENABLE ROW LEVEL SECURITY;
ALTER TABLE blocks ENABLE ROW LEVEL SECURITY;
ALTER TABLE reports ENABLE ROW LEVEL SECURITY;
ALTER TABLE sponsor_slots ENABLE ROW LEVEL SECURITY;

-- Policies (MVP: service key backend handles writes; public read for cards/sponsors)
CREATE POLICY IF NOT EXISTS cards_public_read ON cards
    FOR SELECT USING (expires_at > now());

CREATE POLICY IF NOT EXISTS sponsor_slots_public_read ON sponsor_slots
    FOR SELECT USING (enabled = true);

-- Seed sponsor slots (disabled by default)
INSERT INTO sponsor_slots (slot_key, title, image_url, link_url, community, enabled)
VALUES
    ('home_banner', 'স্পনসর কার্ড', NULL, 'https://example.com', NULL, false),
    ('feed_card', 'ফিড স্পনসর', NULL, 'https://example.com', NULL, false),
    ('match_end', 'ম্যাচ শেষ স্ক্রিন', NULL, 'https://example.com', NULL, false)
ON CONFLICT (slot_key) DO UPDATE SET enabled = EXCLUDED.enabled;
