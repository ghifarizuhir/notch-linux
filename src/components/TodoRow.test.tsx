import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { TodoRow } from "./TodoRow";

const todo = { id: 1, title: "Buy milk", done: false, createdAt: 0, completedAt: null };

test("checkbox toggles the row", () => {
  const onToggle = vi.fn();
  render(<TodoRow todo={todo} onToggle={onToggle} onDelete={() => {}} />);
  fireEvent.click(screen.getByRole("checkbox", { name: /buy milk/i }));
  expect(onToggle).toHaveBeenCalledWith(1, true);
});
