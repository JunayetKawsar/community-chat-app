import React, { useState, useEffect, useRef } from 'react';
import ReactDOM from 'react-dom/client';
import { createRoot } from 'react-dom/client';

// ---------- Config ----------
const WS_URL = (() => {
  const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  const host = window.location.host;
  return `${proto}//${host}/ws`;
})();
const API_URL = window.location.origin;

// ---------- Tiny MessagePack fallback (JSON for MVP simplicity) ----------
// We use JSON over WebSocket for MVP speed; MessagePack can be added later.

// ---------- Helpers ----------
function fmtTime(ts) {
  const d = new Date(ts * 1000);
  return d.toLocaleTimeString('bn-BD', { hour: '2-digit', minute: '2-digit' });
}

function randColor() {
  const colors = ['coral', 'teal', 'amber', 'purple', 'green'];
  return colors[Math.floor(Math.random() * colors.length)];
}

// ---------- Components ---------;

function App() {
  const [screen, setScreen] = useState('landing'); // landing | session | cards | chat | report
  const [me, setMe] = useState(null); // { anon_id, code_name, ... }
  const [cards, setCards] = useState([]);
  const [room, setRoom] = useState(null); // { room_id, partner }
  const [msgs, setMsgs] = useState([]);
  const [input, setInput] = useState('');
  const [partnerOnline, setPartnerOnline] = useState(true);
  const [err, setErr] = useState('');
  const wsRef = useRef(null);
  const msgsEndRef = useRef(null);

  // ---------- Session ----------
  const startSession = async () => {
    try {
      const res = await fetch(`${API_URL}/api/session`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code_name: '' }),
      });
      if (!res.ok) throw new Error('সেশন শুরু করা যায়নি');
      const data = await res.json();
      if (!data.ok) throw new Error(data.message || 'ভুল');
      setMe(data.user);
      connectWs(data.user.anon_id);
      setScreen('cards');
      loadCards();
    } catch (e) {
      setErr(e.message);
    }
  };

  // ---------- WebSocket ----------
  const connectWs = (anonId) => {
    const ws = new WebSocket(WS_URL);
    wsRef.current = ws;

    ws.onopen = () => {
      ws.send(JSON.stringify({ t: 'hello', p: { anon_id: anonId, code_name: me?.code_name } }));
      ws.send(JSON.stringify({ t: 'presence', p: { active: true, ready_game: null } }));
    };

    ws.onmessage = (ev) => {
      const m = JSON.parse(ev.data);
      switch (m.t) {
        case 'helloOk': break;
        case 'matchFound':
          setRoom({ room_id: m.p.room_id, partner: m.p.partner_code_name });
          setMsgs([]);
          setScreen('chat');
          setPartnerOnline(true);
          break;
        case 'matchSearching':
          setErr(`খোঁজা হচ্ছে… ${m.p.elapsed_seconds}s`);
          break;
        case 'msg':
          setMsgs((prev) => [...prev, m.p]);
          scrollToBottom();
          break;
        case 'msgExpired':
          setMsgs((prev) => prev.filter((x) => x.id !== m.p.msg_id));
          break;
        case 'roomEnded':
          setErr('চ্যাট শেষ হয়েছে: ' + m.p.reason);
          setScreen('cards');
          setRoom(null);
          break;
        case 'partnerStatus':
          setPartnerOnline(m.p.online);
          break;
        case 'error':
          setErr(m.p.code + ': ' + m.p.message);
          break;
      }
    };

    ws.onclose = () => {
      setErr('সংযোগותה ছিন্ন হল');
    };
  };

  const sendMsg = (e) => {
    e.preventDefault();
    if (!input.trim()) return;
    if (!partnerOnline) {
      setErr('তিনি এখন অফলাইনে আছেন; অনলাইনে এলে মেসেজ দিন।');
      return;
    }
    const msgId = crypto.randomUUID();
    const now = Math.floor(Date.now() / 1000);
    wsRef.current.send(
      JSON.stringify({
        t: 'msgSend',
        p: { room_id: room.room_id, client_msg_id: msgId, text: input, reply_to: null },
      })
    );
    setMsgs((prev) => [...prev, { id: msgId, from: me.anon_id, text: input, sent_at: now, expires_at: now + 1800 }]);
    setInput('');
    scrollToBottom();
  };

  const startMatch = () => {
    wsRef.current.send(JSON.stringify({ t: 'matchJoin', p: { community: null, region: null } }));
  };

  const leaveRoom = () => {
    wsRef.current.send(JSON.stringify({ t: 'roomLeave', p: { room_id: room.room_id } }));
    setScreen('cards');
    setRoom(null);
    setMsgs([]);
  };

  // ---------- Cards ----------
  const loadCards = async () => {
    try {
      const res = await fetch(`${API_URL}/api/cards`);
      const data = await res.json();
      setCards(Array.isArray(data) ? data : []);
    } catch (e) {
      setErr('কার্ড লোড করা যায়নি');
    }
  };

  // ---------- Render ----------
  useEffect(() => {
    msgsEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [msgs]);

  const scrollToBottom = () => {
    setTimeout(() => msgsEndRef.current?.scrollIntoView({ behavior: 'smooth' }), 100);
  };

  return (
    <div className="app">
      {/* Landing */}
      {screen === 'landing' && (
        <div className="page landing">
          <div className="card">
            <h1>[APP_NAME]</h1>
            <p>অ্যানোনিমাস চ্যাট। কার্ড দেখে কথা বলুন, হারিয়ে যাওয়ার ভয় নেই।</p>
            <p className="small">১৮+ বয়সীনোস্ত্র। আপনার নাম বা ফোন নিয়ে আসতে হবে না।</p>
            <button className="btn primary" onClick={startSession}>
              শুরু করুন
            </button>
            {err && <div className="err">{err}</div>}
          </div>
        </div>
      )}

      {/* Cards Feed */}
      {screen === 'cards' && (
        <div className="page cards">
          <header className="bar">
            <h2>কার্ড ফিড</h2>
            <div className="right">
              <button className="btn ghost" onClick={loadCards}>ন Charge</button>
            </div>
          </header>
          {err && <div className="err">{err}</div>}
          <div className="grid">
            {cards.map((c) => (
              <div key={c.id} className="card feed-card">
                <div className="avatar">{c.code_name.charAt(0)}</div>
                <div className="info">
                  <div className="name">{c.code_name}</div>
                  <div className="community">{c.community}</div>
                  {c.note && <div className="note">"{c.note}"</div>}
                </div>
                <div className="actions">
                  <button className="btn primary small" onClick={() => startMatch()}>
                    কথা বলুন
                  </button>
                </div>
              </div>
            ))}
          </div>
          <div className="nav">
            <button className="btn ghost">আমার কার্ড</button>
            <button className="btn ghost">সেটিংস</button>
          </div>
        </div>
      )}

      {/* Chat */}
      {screen === 'chat' && room && (
        <div className="page chat">
          <header className="bar">
            <button className="btn ghost" onClick={leaveRoom}>[← ফেরত]</button>
            <h2>{room.partner}</h2>
            <span className={partnerOnline ? 'online' : 'offline'}>
              {partnerOnline ? 'অনলাইনে' : 'অফলাইন'}
            </span>
          </header>
          <div className="ttl">মেসেজ ৩০ মিনিটে মুছে যাবে</div>
          <div className="msgs" ref={msgsEndRef}>
            {msgs.map((m) => (
              <div key={m.id} className={`msg ${m.from === me.anon_id ? 'mine' : 'theirs'}`}>
                <div className="bubble">{m.text}</div>
                <div className="time">{fmtTime(m.sent_at)}</div>
              </div>
            ))}
          </div>
          {err && <div className="err">{err}</div>}
          {!partnerOnline && (
            <div className="warn">তিনি এখন অফলাইনে আছেন; অনলাইনে এলে মেসেজ দিন।</div>
          )}
          <form className="composer" onSubmit={sendMsg}>
            <input
              value={input}
              onChange={(e) => setInput(e.target.value)}
              placeholder="মেসেজ লিখুন…"
              disabled={!partnerOnline}
            />
            <button className="btn primary" type="submit" disabled={!input.trim() || !partnerOnline}>
 পাঠান
            </button>
          </form>
          <div className="nav">
            <button className="btn danger" onClick={leaveRoom}>নEXT / শেষ করুন</button>
          </div>
        </div>
      )}
    </div>
  );
}

// ---------- Styles ----------
const style = document.createElement('style');
style.textContent = `
* { box-sizing: border-box; }
body { margin: 0; font-family: system-ui, sans-serif; background: #0E0E11; color: #F2F2F5; }
.app { min-height: 100vh; display: flex; flex-direction: column; }
.page { padding: 16px; max-width: 600px; margin: 0 auto; width: 100%; }
.card { background: #16161B; border: 1px solid #2A2A33; border-radius: 12px; padding: 20px; }
.landing { display: flex; flex-direction: column; align-items: center; justify-content: center; text-align: center; }
.landing h1 { font-size: 32px; margin-bottom: 8px; color: #E03131; }
.landing p { margin-bottom: 16px; opacity: 0.8; }
.btn { border: none; border-radius: 8px; padding: 10px 16px; font-size: 16px; cursor: pointer; }
.btn.primary { background: #E03131; color: white; }
.btn.ghost { background: #1F1F26; color: #F2F2F5; border: 1px solid #2A2A33; }
.btn.danger { background: transparent; color: #E03131; border: 1px solid #E03131; }
.btn.small { padding: 6px 10px; font-size: 14px; }
.err { color: #F08C00; margin: 8px 0; font-size: 14px; }
.bar { display: flex; align-items: center; justify-content: space-between; padding: 12px 16px; background: #16161B; border-bottom: 1px solid #2A2A33; }
.bar h2 { margin: 0; font-size: 18px; }
.right { display: flex; gap: 8px; }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 12px; margin-top: 12px; }
.feed-card { background: #1F1F26; border-radius: 12px; padding: 12px; display: flex; gap: 12px; align-items: center; }
.avatar { width: 44px; height: 44px; border-radius: 50%; background: #E03131; color: white; display: flex; align-items: center; justify-content: center; font-weight: 600; }
.info { flex: 1; }
.name { font-weight: 600; }
.community { font-size: 12px; opacity: 0.7; }
.note { margin-top: 6px; font-size: 14px; opacity: 0.9; }
.actions { display: flex; gap: 8px; }
.online { color: #2F9E44; font-size: 12px; }
.offline { color: #8A8A96; font-size: 12px; }
.ttl { font-size: 12px; opacity: 0.6; text-align: center; margin: 8px 0; }
.msgs { flex: 1; overflow-y: auto; padding: 12px; display: flex; flex-direction: column; gap: 8px; }
.msg { display: flex; flex-direction: column; max-width: 80%; }
.msg.mine { align-self: flex-end; align-items: flex-end; }
.msg.theirs { align-self: flex-start; align-items: flex-start; }
.bubble { padding: 8px 12px; border-radius: 12px; }
.msg.mine .bubble { background: #E03131; color: white; border-bottom-right-radius: 4px; }
.msg.theirs .bubble { background: #1F1F26; color: #F2F2F5; border-bottom-left-radius: 4px; }
.time { font-size: 11px; opacity: 0.5; margin-top: 2px; }
.msg.mine .time { text-align: right; }
.warn { background: #FDECEC; color: #D92D2D; padding: 8px 12px; border-radius: 8px; font-size: 14px; margin: 8px 0; }
.composer { display: flex; gap: 8px; padding: 12px; background: #16161B; border-top: 1px solid #2A2A33; }
.composer input { flex: 1; background: #1F1F26; border: 1px solid #2A2A33; border-radius: 8px; padding: 10px; color: white; }
.nav { display: flex; gap: 8px; padding: 12px 0; justify-content: center; }
`;
document.head.appendChild(style);

const root = createRoot(document.getElementById('root'));
root.render(<App />);
