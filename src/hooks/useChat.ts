import { useCallback, useEffect, useState } from "react";
import {
  cancelChat,
  listMessages,
  newChat,
  onChatDelta,
  onChatDone,
  onChatError,
  sendChat,
} from "../api";
import type { Message } from "../types";

export interface ChatState {
  messages: Message[];
  draft: string;
  streaming: boolean;
  error: string | null;
  send: (content: string) => Promise<void>;
  stop: () => void;
  clear: () => Promise<void>;
}

export function useChat(): ChatState {
  const [messages, setMessages] = useState<Message[]>([]);
  const [draft, setDraft] = useState("");
  const [streaming, setStreaming] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setMessages(await listMessages());
    } catch (cause) {
      setError(String(cause));
    }
  }, []);

  useEffect(() => {
    void load();

    const unlisteners: Array<() => void> = [];
    let cancelled = false;

    const register = async () => {
      const offs = await Promise.all([
        onChatDelta((text) => setDraft((current) => current + text)),
        onChatDone(() => {
          setStreaming(false);
          setDraft("");
          void load();
        }),
        onChatError((message) => {
          setStreaming(false);
          setDraft("");
          setError(message);
          void load();
        }),
      ]);
      if (cancelled) {
        offs.forEach((off) => off());
      } else {
        unlisteners.push(...offs);
      }
    };
    void register();

    return () => {
      cancelled = true;
      unlisteners.forEach((off) => off());
    };
  }, [load]);

  const send = useCallback(async (content: string) => {
    setError(null);
    setDraft("");
    setStreaming(true);
    try {
      await sendChat(content);
    } catch (cause) {
      setStreaming(false);
      setError(String(cause));
      throw cause;
    }
  }, []);

  const stop = useCallback(() => {
    void cancelChat();
  }, []);

  const clear = useCallback(async () => {
    try {
      await newChat();
      setMessages([]);
      setDraft("");
      setError(null);
    } catch (cause) {
      setError(String(cause));
    }
  }, []);

  return { messages, draft, streaming, error, send, stop, clear };
}
