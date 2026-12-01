import { useCallback, useEffect, useState } from "react";
import {
  cancelAction,
  cancelChat,
  confirmAction,
  listMessages,
  newChat,
  onChatActions,
  onChatDelta,
  onChatDone,
  onChatError,
  retryChat,
  sendChat,
} from "../api";
import type { ActionProposal, Message } from "../types";

export interface ChatState {
  messages: Message[];
  draft: string;
  streaming: boolean;
  error: string | null;
  proposals: ActionProposal[];
  busyAction: string | null;
  retryable: boolean;
  send: (content: string) => Promise<void>;
  stop: () => void;
  clear: () => Promise<void>;
  retry: () => Promise<void>;
  confirm: (id: string) => Promise<void>;
  cancel: (id: string) => Promise<void>;
}

export function useChat(): ChatState {
  const [messages, setMessages] = useState<Message[]>([]);
  const [draft, setDraft] = useState("");
  const [streaming, setStreaming] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [proposals, setProposals] = useState<ActionProposal[]>([]);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [retryable, setRetryable] = useState(false);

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
          setRetryable(false);
          setDraft("");
          void load();
        }),
        onChatError((message) => {
          setStreaming(false);
          setRetryable(true);
          setDraft("");
          setError(message);
          void load();
        }),
        onChatActions((next) => setProposals(next)),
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
    setProposals([]);
    setRetryable(false);
    setStreaming(true);
    try {
      await sendChat(content);
    } catch (cause) {
      setStreaming(false);
      setRetryable(false);
      setError(String(cause));
      throw cause;
    }
  }, []);

  const stop = useCallback(() => {
    void cancelChat();
  }, []);

  const retry = useCallback(async () => {
    setError(null);
    setDraft("");
    setProposals([]);
    setStreaming(true);
    try {
      await retryChat();
    } catch (cause) {
      setStreaming(false);
      setError(String(cause));
    }
  }, []);

  const clear = useCallback(async () => {
    try {
      await newChat();
      setMessages([]);
      setDraft("");
      setError(null);
      setProposals([]);
      setBusyAction(null);
      setRetryable(false);
    } catch (cause) {
      setError(String(cause));
    }
  }, []);

  const confirm = useCallback(async (id: string) => {
    setBusyAction(id);
    try {
      const note = await confirmAction(id);
      setMessages((current) => [...current, note]);
      setProposals((current) => current.filter((proposal) => proposal.id !== id));
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusyAction(null);
    }
  }, []);

  const cancel = useCallback(async (id: string) => {
    setProposals((current) => current.filter((proposal) => proposal.id !== id));
    try {
      await cancelAction(id);
    } catch (cause) {
      setError(String(cause));
    }
  }, []);

  return {
    messages,
    draft,
    streaming,
    error,
    proposals,
    busyAction,
    retryable,
    send,
    stop,
    clear,
    retry,
    confirm,
    cancel,
  };
}
