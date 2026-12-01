import { useRef, useState } from "react";
import { KeyRound, MessageCircle, X } from "lucide-react";
import type { ActionProposal, Message } from "../types";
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
  onOpenSettings: () => void;
  proposals: ActionProposal[];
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
  onOpenSettings,
  proposals,
  onConfirm,
  onCancel,
  onOpenLink,
}: ChatTabProps) {
  const composer = useRef<ComposerHandle>(null);
  const [dismissedError, setDismissedError] = useState<string | null>(null);
  const empty = messages.length === 0 && !draft;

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
          <button
            type="button"
            className="row-action"
            aria-label="Dismiss error"
            onClick={() => setDismissedError(error)}
          >
            <X size={13} aria-hidden="true" />
          </button>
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
            <div key={proposal.id} className="action-card">
              <div className="action-copy">
                <span className="action-kind">
                  {proposal.kind === "addTodo" ? "Add to-do" : "Add reminder"}
                </span>
                <strong>{proposal.title}</strong>
                {proposal.kind === "addReminder" ? (
                  <span className="action-detail">{proposal.label}</span>
                ) : null}
              </div>
              <div className="action-buttons">
                <button
                  type="button"
                  className="secondary-button"
                  onClick={() => onCancel(proposal.id)}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  className="primary-text-button"
                  onClick={() => onConfirm(proposal.id)}
                >
                  Confirm
                </button>
              </div>
            </div>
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
