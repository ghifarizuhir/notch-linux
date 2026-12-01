import { useEffect, useRef } from "react";
import type { Message } from "../types";
import { Markdown } from "./Markdown";

interface MessageListProps {
  messages: Message[];
  draft: string;
  onOpenLink?: (url: string) => void;
}

export function MessageList({ messages, draft, onOpenLink }: MessageListProps) {
  const scroll = useRef<HTMLDivElement>(null);
  const stickToBottom = useRef(true);

  useEffect(() => {
    if (!stickToBottom.current) return;
    const element = scroll.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [messages, draft]);

  return (
    <div
      ref={scroll}
      className="chat-scroll"
      onScroll={() => {
        const element = scroll.current;
        if (!element) return;
        stickToBottom.current =
          element.scrollHeight - element.scrollTop - element.clientHeight < 40;
      }}
    >
      {messages.map((message) => {
        if (message.role === "note") {
          return (
            <div key={message.id} className="note-chip">
              {message.content}
            </div>
          );
        }
        if (message.role === "user") {
          return (
            <div key={message.id} className="message user">
              <div className="user-bubble">{message.content}</div>
            </div>
          );
        }
        return (
          <div key={message.id} className="message assistant">
            <Markdown content={message.content} onOpenLink={onOpenLink} />
          </div>
        );
      })}

      {draft ? (
        <div className="message assistant">
          <Markdown content={draft} onOpenLink={onOpenLink} />
          <span className="stream-cursor" aria-hidden="true" />
        </div>
      ) : null}
    </div>
  );
}
