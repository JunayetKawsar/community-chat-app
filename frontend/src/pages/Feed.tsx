import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { http } from '../api/http';
import { useSessionStore } from '../store/session';
import { wsClient } from '../api/ws';
import type { Card } from '../types';

export default function Feed() {
  const navigate = useNavigate();
  const { session } = useSessionStore();
  const [cards, setCards] = useState<Card[]>([]);
  const [community, setCommunity] = useState('all');

  const communities = ['all', 'gamers', 'anime', 'students', 'doctors', 'teachers', 'general'];

  useEffect(() => {
    loadCards();
  }, [community]);

  const loadCards = async () => {
    try {
      const params = community !== 'all' ? `?community=${community}` : '';
      const data = await http.get<Card[]>(`/cards${params}`);
      setCards(data);
    } catch (e) {
      console.error('Failed to load cards:', e);
    }
  };

  const handleMatch = () => {
    navigate('/match');
  };

  const handleCardClick = (_card: Card) => {
    // Send intro request via WS (for MVP, just start random match)
    wsClient.send({
      t: 'matchJoin',
      p: { community: _card.community },
    });
    navigate('/match');
  };

  return (
    <div className="page">
      <header className="header">
        <h1>কার্ড ফিড</h1>
        <div className="nav">
          <button className="btn btn-ghost" onClick={() => navigate('/match')}>
            ম্যাচ
          </button>
          <span className="badge">{session?.code_name}</span>
        </div>
      </header>

      <div className="container" style={{ paddingTop: '1rem' }}>
        {/* Community filter */}
        <div style={{ display: 'flex', gap: '0.5rem', overflowX: 'auto', paddingBottom: '1rem' }}>
          {communities.map((c) => (
            <button
              key={c}
              className={`btn ${community === c ? 'btn-primary' : 'btn-secondary'}`}
              onClick={() => setCommunity(c)}
              style={{ whiteSpace: 'nowrap' }}
            >
              {c}
            </button>
          ))}
        </div>

        {/* Cards grid */}
        {cards.length === 0 ? (
          <div className="empty">
            <p>এখন কেউ অনলাইনে নেই</p>
            <button className="btn btn-primary" onClick={handleMatch} style={{ marginTop: '1rem' }}>
              Instant Match
            </button>
          </div>
        ) : (
          <div className="grid grid-2">
            {cards.map((card) => (
              <div key={card.id} className="card" onClick={() => handleCardClick(card)} style={{ cursor: 'pointer' }}>
                <div style={{ display: 'flex', gap: '1rem', alignItems: 'center' }}>
                  <div
                    className="avatar"
                    style={{ background: `var(--brand)` }}
                  >
                    {card.code_name.charAt(0).toUpperCase()}
                  </div>
                  <div style={{ flex: 1 }}>
                    <div style={{ fontWeight: 600 }}>{card.code_name}</div>
                    <div style={{ color: 'var(--text-3)', fontSize: '0.875rem' }}>
                      {card.community}
                    </div>
                  </div>
                </div>
                {card.note && (
                  <p style={{ marginTop: '1rem', color: 'var(--text-2)', fontSize: '0.875rem' }}>
                    "{card.note}"
                  </p>
                )}
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
