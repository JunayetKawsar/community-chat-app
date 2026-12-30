// Shared types between frontend and backend

export interface Session {
  anon_id: string;
  code_name: string;
  avatar_seed: string;
  color_badge: string;
  tags: string[];
  theme: string;
  lang: string;
}

export interface Card {
  id: string;
  anon_id: string;
  code_name: string;
  avatar_seed: string;
  color_badge: string;
  community: string;
  template: Record<string, unknown>;
  note?: string | null;
  ready_game?: string | null;
}

// WebSocket message types
export type WsIn =
  | { t: 'hello'; p: { anon_id?: string; code_name?: string; theme?: string; lang?: string } }
  | { t: 'presence'; p: { active: boolean; ready_game?: string | null } }
  | { t: 'matchJoin'; p: { community?: string; region?: string } }
  | { t: 'matchCancel' }
  | { t: 'msgSend'; p: { room_id: string; client_msg_id: string; text: string; reply_to?: string | null } }
  | { t: 'reactionAdd'; p: { room_id: string; msg_id: string; emoji: string } }
  | { t: 'roomNext'; p: { room_id: string } }
  | { t: 'roomLeave'; p: { room_id: string } };

export type WsOut =
  | { t: 'helloOk'; p: Session }
  | { t: 'presence'; p: { anon_id: string; active: boolean; ready_game?: string | null } }
  | {
      t: 'matchFound';
      p: {
        room_id: string;
        partner_code_name: string;
        partner_avatar: string;
        partner_badge: string;
        shared_tags: string[];
      };
    }
  | { t: 'matchSearching'; p: { elapsed_seconds: number } }
  | {
      t: 'msg';
      p: {
        id: string;
        from: string;
        text: string;
        sent_at: number;
        expires_at: number;
        reply_to?: string | null;
      };
    }
  | { t: 'msgExpired'; p: { msg_id: string } }
  | { t: 'roomEnded'; p: { room_id: string; reason: string } }
  | { t: 'partnerStatus'; p: { room_id: string; online: boolean } }
  | { t: 'error'; p: { code: string; message: string } };

export interface ChatMessage {
  id: string;
  from: string;
  text: string;
  sent_at: number;
  expires_at: number;
  reply_to?: string | null;
}

export interface Room {
  id: string;
  partner: {
    code_name: string;
    avatar_seed: string;
    color_badge: string;
  };
  shared_tags: string[];
  online: boolean;
}
