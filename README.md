# Community Chat App

Anonymous community intro + 1-on-1 chat platform (MVP v1.0).

## Architecture

```
┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐
│   Frontend      │     │    Backend      │     │    Supabase     │
│  (React + TS)   │────▶│ (Rust + Axum)   │────▶│  (PostgreSQL)   │
│  Port: 3000     │     │  Port: 8080     │     │  Port: 5432     │
└─────────────────┘     └─────────────────┘     └─────────────────┘
                               │
                               │ WebSocket
                               ▼
                        ┌─────────────────┐
                        │   RAM Storage   │
                        │ (30-min TTL)    │
                        └─────────────────┘
```

## Tech Stack

- **Backend:** Rust (Axum, tokio-tungstenite)
- **Database:** Supabase Free (PostgreSQL)
- **Frontend:** React + TypeScript + Vite
- **Hosting:** belmo.io 512MB + Cloudflare Pages

## Features

- Anonymous sessions (cookie-based, no signup)
- Community intro cards (gamers, anime, students, etc.)
- 1-on-1 WebSocket chat
- 30-minute message TTL (auto-delete)
- Instant random match
- PII filtering (phone, email, social handles blocked)

## Setup

### Backend

```bash
cd backend
cp .env.example .env
# Edit .env with your Supabase credentials

cargo run --release
```

### Frontend

```bash
cd frontend
npm install
npm run dev
```

### Database

Run `backend/schema.sql` in Supabase SQL Editor.

## Environment Variables

### Backend (.env)

```
DATABASE_URL=postgresql://...
BLOCK_HMAC_SECRET=your-secret-key
RUST_LOG=info
```

### Frontend

Vite dev server proxies `/api` and `/ws` to backend on port 8080.

## Development

1. Start Supabase project and run schema.sql
2. Start backend: `cd backend && cargo run`
3. Start frontend: `cd frontend && npm run dev`
4. Open http://localhost:3000

## Deployment

- Backend: Deploy Rust binary to belmo.io (Debian 12)
- Frontend: Build with `npm run build`, deploy to Cloudflare Pages

## License

MIT
