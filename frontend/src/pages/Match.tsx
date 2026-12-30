import { useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { useChatStore } from '../store/chat';
import { wsClient } from '../api/ws';

export default function Match() {
  const navigate = useNavigate();
  const { room, searching, searchElapsed, setSearching } = useChatStore();

  useEffect(() => {
    // Start matching when page loads
    setSearching(true, 0);
    wsClient.send({
      t: 'matchJoin',
      p: { community: undefined, region: undefined },
    });
  }, [setSearching]);

  useEffect(() => {
    // Navigate to chat when match found
    if (room) {
      navigate('/chat');
    }
  }, [room, navigate]);

  const handleCancel = () => {
    wsClient.send({ t: 'matchCancel' });
    setSearching(false);
    navigate('/feed');
  };

  return (
    <div className="page">
      <header className="header">
        <h1>ম্যাচ</h1>
        <button className="btn btn-ghost" onClick={handleCancel}>
          বাতিল
        </button>
      </header>

      <div
        style={{
          flex: 1,
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          justifyContent: 'center',
          gap: '1rem',
        }}
      >
        {searching ? (
          <>
            <div style={{ fontSize: '3rem' }}>⏳</div>
            <p style={{ color: 'var(--text-2)' }}>খোঁজা হচ্ছে...</p>
            <p style={{ color: 'var(--text-3)', fontSize: '0.875rem' }}>
              {searchElapsed} সেকেন্ড
            </p>
          </>
        ) : (
          <p style={{ color: 'var(--text-2)' }}>প্রস্তুত হচ্ছে...</p>
        )}
      </div>
    </div>
  );
}
