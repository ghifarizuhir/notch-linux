import {
  forwardRef,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { ArrowUp, Square } from "lucide-react";

export interface ComposerHandle {
  setValue: (value: string) => void;
  focus: () => void;
}

interface ComposerProps {
  disabled: boolean;
  streaming: boolean;
  onSend: (text: string) => void | Promise<void>;
  onStop: () => void;
}

export const Composer = forwardRef<ComposerHandle, ComposerProps>(
  function Composer({ disabled, streaming, onSend, onStop }, ref) {
    const [value, setValue] = useState("");
    const textarea = useRef<HTMLTextAreaElement>(null);

    useImperativeHandle(ref, () => ({
      setValue: (next: string) => {
        setValue(next);
        requestAnimationFrame(() => {
          const element = textarea.current;
          element?.focus();
          element?.setSelectionRange(next.length, next.length);
        });
      },
      focus: () => textarea.current?.focus(),
    }));

    useEffect(() => {
      const element = textarea.current;
      if (!element) return;
      element.style.height = "0px";
      element.style.height = `${Math.min(element.scrollHeight, 120)}px`;
    }, [value]);

    const send = async () => {
      const text = value.trim();
      if (!text || disabled) return;
      try {
        await onSend(value);
        setValue("");
      } catch {
        // Keep the text so the user can retry.
      }
    };

    const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
      if (
        event.key === "Enter" &&
        !event.shiftKey &&
        !event.nativeEvent.isComposing
      ) {
        event.preventDefault();
        void send();
      }
    };

    return (
      <div className="composer">
        <textarea
          ref={textarea}
          className="composer-input"
          rows={1}
          value={value}
          placeholder="Ask anything…"
          aria-label="Message"
          disabled={disabled || streaming}
          onChange={(event) => setValue(event.currentTarget.value)}
          onKeyDown={onKeyDown}
        />
        {streaming ? (
          <button
            type="button"
            className="composer-button stop"
            aria-label="Stop"
            onClick={onStop}
          >
            <Square size={12} fill="currentColor" aria-hidden="true" />
          </button>
        ) : (
          <button
            type="button"
            className="composer-button"
            aria-label="Send"
            disabled={!value.trim() || disabled}
            onClick={() => void send()}
          >
            <ArrowUp size={16} aria-hidden="true" />
          </button>
        )}
      </div>
    );
  },
);
