import { create } from 'zustand';
import type { ChatMessage, Room } from '../types';

interface ChatState {
  room: Room | null;
  messages: ChatMessage[];
  searching: boolean;
  searchElapsed: number;
  setRoom: (room: Room | null) => void;
  addMessage: (msg: ChatMessage) => void;
  removeMessage: (msg_id: string) => void;
  clearMessages: () => void;
  setSearching: (searching: boolean, elapsed?: number) => void;
  setPartnerOnline: (online: boolean) => void;
}

export const useChatStore = create<ChatState>()((set) => ({
  room: null,
  messages: [],
  searching: false,
  searchElapsed: 0,
  setRoom: (room) => set({ room, messages: [] }),
  addMessage: (msg) =>
    set((state) => ({
      messages: [...state.messages, msg],
    })),
  removeMessage: (msg_id) =>
    set((state) => ({
      messages: state.messages.filter((m) => m.id !== msg_id),
    })),
  clearMessages: () => set({ messages: [], room: null }),
  setSearching: (searching, elapsed = 0) => set({ searching, searchElapsed: elapsed }),
  setPartnerOnline: (online) =>
    set((state) => ({
      room: state.room ? { ...state.room, online } : null,
    })),
}));
