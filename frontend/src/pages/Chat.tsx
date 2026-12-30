import { useState, useRef, useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { useChatStore } from '../store/chat';
import { useSessionStore } from '../store/session';
import { wsClient } from '../api/ws';

export default function Chat() {
  const navigate = useNavigate();
  const { room, messages } = useChatStore();
  const { session } = useSessionStore();
  const [input, setInput] = useState('');
  const messagesEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!room) {
      navigate('/feed');
    }
  }, [room, navigate]);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages]);

  if (!room || !session) return null;

  const handleSend = (e: React.FormEvent) => {
    e.preventDefault();
    if (!input.trim()) return;

    const client_msg_id = crypto.randomUUID();
    wsClient.send({
      t: 'msgSend',
      p: {
        room_id: room.id,
        client_msg_id,
        text: input.trim(),
        reply_to: null,
      },
    });
    setInput('');
  };

  const handleLeave = () => {
    wsClient.send({
      t: 'roomLeave',
      p: { room_id: room.id },
    });
    navigate('/feed');
  };

  const handleNext = () => {
    wsClient.send({
      t: 'roomNext',
      p: { room_id: room.id },
    });
    navigate('/match');
  };

  return (
    <div className="page">
      <header className="header">
        <div style={{ display: 'flex', alignItems: 'center', gap: '0.75rem' }}>
          <button className="btn btn-ghost" onClick={handleLeave}>
            ←
          </button>
          <div
            className="avatar"
            style={{
              width: 40,
              height: 40,
              fontSize: '1rem',
              background: `var(--brand)`,
            }}
          >
            {room.partner.code_name.charAt(0).toUpperCase()}
          </div>
          <div>
            <div style={{ fontWeight: 600 }}>{room.partner.code_name}</div>
            <div style={{ fontSize: '0.75rem', color: 'var(--text-3)' }}>
              <span className={`dot ${room.online ? 'dot-online' : 'dot-offline'}`} />
              {room.online ? 'অনলাইনে' : 'অফলাইন'}
            </div>
          </div>
        </div>
        <button className="btn btn-secondary" onClick={handleNext}>
          Next
        </button>
      </header>

      {!room.online && (
        <div className="warning" style={{ margin: '1rem' }}>
          তিনি এখন অফলাইনে আছেন; অনলাইনে এলে মেসেজ দিন।
        </div>
      )}

      <div style={{ flex: 1, overflowY: 'auto', padding: '1rem' }}>
        {messages.map((msg) => {
          const isMine = msg.from === session.anon_id;
          return (
            <div
              key={msg.id}
              style={{
                display: 'flex',
                justifyContent: isMine ? 'flex-end' : 'flex-start',
                marginBottom: '0.5rem',
              }}
            >
              <div
                style={{
                  maxWidth: '70%',
                  padding: '0.75rem 1rem',
                  borderRadius: isMine ? '12px 12px 4px 12px' : '12px 12px 12px 4px',
                  background: isMine ? 'var(--brand)' : 'var(--bg-2)',
                  color: isMine ? 'white' : 'var(--text-1)',
                }}
              >
                {msg.text}
              </div>
            </div>
          );
        })}
        <div ref={messagesEndRef} />
      </div>

      <form
        onSubmit={handleSend}
        style={{
          display: 'flex',
          gap: '0.5rem',
          padding: '1rem',
          background: 'var(--bg-1)',
          borderTop: '1px solid var(--border)',
        }}
      >
        <input
          className="input"
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="মেসেজ লিখুন..."
          disabled={!room.online}
          style={{ flex: 1 }}
        />
        <button className="btn btn-primary" type="submit" disabled={!input.trim() || !room.online}>
          পাঠান
        </button>
      </form>
    </div>
  );
}
