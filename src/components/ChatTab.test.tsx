import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { ChatTab } from "./ChatTab";
import type { Message } from "../types";

const base = {
  messages: [] as Message[],
  draft: "",
  streaming: false,
  error: null,
  hasKey: true,
  onSend: vi.fn(),
  onStop: vi.fn(),
  onClear: vi.fn(),
  onOpenSettings: vi.fn(),
  proposals: [],
  onConfirm: vi.fn(),
  onCancel: vi.fn(),
  onOpenLink: vi.fn(),
};

test("an example prompt fills the composer", () => {
  render(<ChatTab {...base} />);
  fireEvent.click(screen.getByRole("button", { name: /remind me to/i }));
  expect(screen.getByPlaceholderText(/ask anything/i)).toHaveValue("Remind me to ");
});

test("a dismissed error reappears when the same error recurs", () => {
  const { rerender } = render(<ChatTab {...base} error="Rate limited." />);
  fireEvent.click(screen.getByRole("button", { name: /dismiss error/i }));
  expect(screen.queryByText("Rate limited.")).toBeNull();
  rerender(<ChatTab {...base} error={null} />);
  rerender(<ChatTab {...base} error="Rate limited." />);
  expect(screen.getByText("Rate limited.")).toBeInTheDocument();
});

test("Retry is only offered for retryable errors", () => {
  const { rerender } = render(<ChatTab {...base} error="Rate limited." />);
  expect(screen.queryByRole("button", { name: /retry/i })).toBeNull();
  rerender(<ChatTab {...base} error="Rate limited." onRetry={vi.fn()} />);
  expect(screen.getByRole("button", { name: /retry/i })).toBeInTheDocument();
});

test("a note renders as a chip", () => {
  render(
    <ChatTab
      {...base}
      messages={[
        { id: 1, role: "note", content: "Reminder added: Stretch", createdAt: 0 },
      ]}
    />,
  );
  expect(screen.getByText(/reminder added: stretch/i)).toHaveClass("note-chip");
});
