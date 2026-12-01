import { useEffect, useRef, useState } from "react";
import { KeyRound, MessageCircle, X } from "lucide-react";
import type { ActionProposal, Message } from "../types";
import { ActionCard } from "./ActionCard";
import { Composer, type ComposerHandle } from "./Composer";
import { MessageList } from "./MessageList";

interface ChatTabProps {
  messages: Message[];
  draft: string;
  streaming: boolean;
  error: string | null;
  hasKey: boolean;
  onSend: (text: string) => void | Promise<void>;
  onStop: () => void;
  onClear: () => void;
  onRetry?: () => void;
  onOpenSettings: () => void;
  proposals: ActionProposal[];
  busyAction?: string | null;
  focusToken?: number;
  onConfirm: (id: string) => void;
  onCancel: (id: string) => void;
  onOpenLink: (url: string) => void;
}

const EXAMPLES: Array<{ label: string; value: string }> = [
  { label: "Remind me to…", value: "Remind me to " },
  { label: "Add … to my list", value: "Add  to my list" },
  { label: "What's on my plate today?", value: "What's on my plate today?" },
];

export function ChatTab({
  messages,
  draft,
  streaming,
  error,
  hasKey,
  onSend,
  onStop,
  onClear,
  onRetry,
  onOpenSettings,
  proposals,
  busyAction = null,
  focusToken,
  onConfirm,
  onCancel,
  onOpenLink,
}: ChatTabProps) {
  const composer = useRef<ComposerHandle>(null);
  const [dismissedError, setDismissedError] = useState<string | null>(null);
  const empty = messages.length === 0 && !draft;

  useEffect(() => {
    if (focusToken !== undefined) composer.current?.focus();
  }, [focusToken]);

  useEffect(() => {
    if (!error) setDismissedError(null);
  }, [error]);

  return (
    <div className="tab-body chat-tab">
      <div className="chat-toolbar">
        <span className="chat-heading">Chat</span>
        <button
          type="button"
          className="text-button"
          onClick={onClear}
          disabled={streaming}
        >
          New chat
        </button>
      </div>

      {error && error !== dismissedError ? (
        <div className="chat-error" role="alert">
          <span>{error}</span>
          <div className="chat-error-actions">
            {onRetry ? (
              <button
                type="button"
                className="text-button"
                onClick={onRetry}
              >
                Retry
              </button>
            ) : null}
            <button
              type="button"
              className="row-action"
              aria-label="Dismiss error"
              onClick={() => setDismissedError(error)}
            >
              <X size={13} aria-hidden="true" />
            </button>
          </div>
        </div>
      ) : null}

      {!hasKey ? (
        <div className="setup-card">
          <KeyRound size={18} aria-hidden="true" />
          <p>Add an OpenRouter key to start chatting.</p>
          <button type="button" className="secondary-button" onClick={onOpenSettings}>
            Open settings
          </button>
        </div>
      ) : null}

      {empty && hasKey ? (
        <div className="chat-empty">
          <MessageCircle size={24} aria-hidden="true" />
          <h2>What's on your mind?</h2>
          <div className="example-prompts">
            {EXAMPLES.map((example) => (
              <button
                key={example.label}
                type="button"
                className="example-prompt"
                onClick={() => composer.current?.setValue(example.value)}
              >
                {example.label}
              </button>
            ))}
          </div>
        </div>
      ) : (
        <MessageList messages={messages} draft={draft} onOpenLink={onOpenLink} />
      )}

      {proposals.length > 0 ? (
        <div className="action-list">
          {proposals.map((proposal) => (
            <ActionCard
              key={proposal.id}
              proposal={proposal}
              busy={busyAction === proposal.id}
              onConfirm={onConfirm}
              onCancel={onCancel}
            />
          ))}
        </div>
      ) : null}

      <Composer
        ref={composer}
        disabled={!hasKey}
        streaming={streaming}
        onSend={onSend}
        onStop={onStop}
      />
    </div>
  );
}
