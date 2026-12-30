import { useNavigate } from 'react-router-dom';
import { useSessionStore } from '../store/session';

export default function Landing() {
  const navigate = useNavigate();
  const { session } = useSessionStore();

  const handleStart = () => {
    if (session) {
      navigate('/feed');
    }
  };

  return (
    <div className="page">
      <div style={{ flex: 1, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
        <div className="card" style={{ maxWidth: 480, textAlign: 'center' }}>
          <h1 style={{ fontSize: '2rem', marginBottom: '1rem', color: 'var(--brand)' }}>
            Community Chat
          </h1>
          <p style={{ color: 'var(--text-2)', marginBottom: '2rem' }}>
            অ্যানোনিমাস কমিউনিটি ইন্ট্রো ও ১-অন-১ চ্যাট। কার্ড দেখে কথা বলুন, হারিয়ে যাওয়ার ভয় নেই।
          </p>
          <p style={{ color: 'var(--text-3)', fontSize: '0.875rem', marginBottom: '2rem' }}>
            ১৮+ বয়সী। আপনার নাম বা ফোন নিয়ে আসতে হবে না।
          </p>
          <button className="btn btn-primary" onClick={handleStart} disabled={!session}>
            {session ? 'শুরু করুন' : 'লোড হচ্ছে...'}
          </button>
        </div>
      </div>
    </div>
  );
}
