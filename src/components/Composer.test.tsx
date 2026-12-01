import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { Composer } from "./Composer";

test("Enter sends, Shift+Enter does not", () => {
  const onSend = vi.fn();
  render(
    <Composer
      disabled={false}
      streaming={false}
      onSend={onSend}
      onStop={() => {}}
    />,
  );
  const box = screen.getByPlaceholderText(/ask anything/i);
  fireEvent.change(box, { target: { value: "hello" } });
  fireEvent.keyDown(box, { key: "Enter", shiftKey: true });
  expect(onSend).not.toHaveBeenCalled();
  fireEvent.keyDown(box, { key: "Enter" });
  expect(onSend).toHaveBeenCalledWith("hello");
});
