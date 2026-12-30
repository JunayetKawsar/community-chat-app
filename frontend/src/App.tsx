import { useEffect } from 'react';
import { BrowserRouter, Routes, Route, Navigate } from 'react-router-dom';
import { useSessionStore } from './store/session';
import { useChatStore } from './store/chat';
import { wsClient } from './api/ws';
import { http } from './api/http';
import Landing from './pages/Landing';
import Feed from './pages/Feed';
import Chat from './pages/Chat';
import Match from './pages/Match';
import './App.css';
import type { Session, WsOut } from './types';

function App() {
  const { session, setSession } = useSessionStore();
  const { setRoom, addMessage, removeMessage, clearMessages, setSearching, setPartnerOnline } =
    useChatStore();

  useEffect(() => {
    // Connect WebSocket on app start
    wsClient.connect();

    // Subscribe to WS messages
    const unsubscribe = wsClient.subscribe((msg: WsOut) => {
      switch (msg.t) {
        case 'helloOk':
          setSession(msg.p);
          break;
        case 'matchFound':
          setRoom({
            id: msg.p.room_id,
            partner: {
              code_name: msg.p.partner_code_name,
              avatar_seed: msg.p.partner_avatar,
              color_badge: msg.p.partner_badge,
            },
            shared_tags: msg.p.shared_tags,
            online: true,
          });
          setSearching(false);
          break;
        case 'matchSearching':
          setSearching(true, msg.p.elapsed_seconds);
          break;
        case 'msg':
          addMessage(msg.p);
          break;
        case 'msgExpired':
          removeMessage(msg.p.msg_id);
          break;
        case 'roomEnded':
          clearMessages();
          break;
        case 'partnerStatus':
          setPartnerOnline(msg.p.online);
          break;
        case 'error':
          console.error('[WS Error]', msg.p);
          break;
      }
    });

    return () => {
      unsubscribe();
    };
  }, [setSession, setRoom, addMessage, removeMessage, clearMessages, setSearching, setPartnerOnline]);

  // Create or restore session
  useEffect(() => {
    if (!session) {
      // Create new session
      http.post<{ ok: boolean; user: Session }>('/session', {}).then((res) => {
        if (res.ok) {
          setSession(res.user);
          wsClient.send({
            t: 'hello',
            p: { anon_id: res.user.anon_id, code_name: res.user.code_name },
          });
        }
      });
    } else {
      // Restore session
      wsClient.send({
        t: 'hello',
        p: { anon_id: session.anon_id, code_name: session.code_name },
      });
    }
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Landing />} />
        <Route path="/feed" element={session ? <Feed /> : <Navigate to="/" />} />
        <Route path="/chat" element={session ? <Chat /> : <Navigate to="/" />} />
        <Route path="/match" element={session ? <Match /> : <Navigate to="/" />} />
      </Routes>
    </BrowserRouter>
  );
}

export default App;
