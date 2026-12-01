import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { RemindersTab } from "./RemindersTab";

const now = new Date(2026, 11, 1, 16, 0).getTime();
const overdue = {
  id: 1,
  title: "Stretch",
  dueAtUtc: now - 60_000,
  firedAt: null,
  done: false,
  createdAt: 0,
};

test("groups overdue items and toggles them", () => {
  const onToggle = vi.fn();
  render(
    <RemindersTab
      reminders={[overdue]}
      now={now}
      loading={false}
      error={null}
      onAdd={vi.fn()}
      onToggle={onToggle}
      onDelete={vi.fn()}
    />,
  );
  expect(screen.getByText("Overdue")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("checkbox", { name: /stretch/i }));
  expect(onToggle).toHaveBeenCalledWith(1, true);
});
