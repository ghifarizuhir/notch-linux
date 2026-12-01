import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { ActionCard } from "./ActionCard";

const reminder = {
  id: "a1",
  kind: "addReminder" as const,
  title: "Call dentist",
  dueAtLocal: "2030-01-02T09:00",
  label: "Call dentist · Wed 09:00",
};

test("shows the proposal and confirms it", () => {
  const onConfirm = vi.fn();
  render(
    <ActionCard
      proposal={reminder}
      busy={false}
      onConfirm={onConfirm}
      onCancel={() => {}}
    />,
  );
  expect(screen.getByText("Call dentist")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /confirm/i }));
  expect(onConfirm).toHaveBeenCalledWith("a1");
});
