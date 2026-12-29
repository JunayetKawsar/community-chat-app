# community-chat-app

Anonymous community intro + 1-on-1 chat app (MVP v1.0)

## Stack
- **Backend:** Rust (Axum + tokio-tungstenite WebSocket) + MessagePack
- **Database:** Supabase Free (PostgreSQL)
- **Frontend:** React + Vite
- **Deploy:** Debian 12 minimal + systemd + Caddy

## Structure
```
backend/          # Rust backend
  Cargo.toml
  src/
  schema.sql
frontend/         # React + Vite frontend
  package.json
  src/main.jsx
  index.html
  vite.config.js
docs/             # Documentation
  PRD.md
  TRD.md
  APP_FLOW.md
  UI_UX.md
```

## Quick Start

### Backend
```bash
cd backend
cargo build --release
cp .env.example .env  # edit with your DATABASE_URL and BLOCK_HMAC_SECRET
./target/release/community_chat_backend
```

### Frontend
```bash
cd frontend
npm install
npm run build
# serve dist/ via Caddy or nginx
```

### Database
Run `backend/schema.sql` in Supabase SQL Editor.

## Environment Variables
Create `backend/.env`:
```
DATABASE_URL=postgresql://...
BLOCK_HMAC_SECRET=your-32-char-secret
```

## License
MIT
