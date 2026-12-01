import { formatDue, groupReminders, defaultReminderInput, nextReminderLabel } from "./time";
import type { Reminder } from "../types";

const now = new Date(2026, 11, 1, 16, 0).getTime();
const at = (d: Date) => d.getTime();

test("formats today, tomorrow, and overdue in local time", () => {
  expect(formatDue(at(new Date(2026, 11, 1, 18, 30)), now)).toBe("Today 18:30");
  expect(formatDue(at(new Date(2026, 11, 2, 9, 0)), now)).toBe("Tomorrow 09:00");
  expect(formatDue(at(new Date(2026, 11, 1, 15, 0)), now)).toBe("Overdue · 15:00");
});

test("groups overdue, today, upcoming", () => {
  const r = (id: number, due: Date): Reminder => ({
    id,
    title: `r${id}`,
    dueAtUtc: due.getTime(),
    firedAt: null,
    done: false,
    createdAt: 0,
  });
  const groups = groupReminders(
    [
      r(1, new Date(2026, 11, 1, 15, 0)),
      r(2, new Date(2026, 11, 1, 20, 0)),
      r(3, new Date(2026, 11, 3, 9, 0)),
    ],
    now,
  );
  expect(groups.overdue.map((x) => x.id)).toEqual([1]);
  expect(groups.today.map((x) => x.id)).toEqual([2]);
  expect(groups.upcoming.map((x) => x.id)).toEqual([3]);
});

test("default reminder input is the next hour", () => {
  expect(defaultReminderInput(new Date(2026, 11, 1, 16, 25))).toBe("2026-12-01T17:00");
});

test("pill shows the soonest reminder within 24 hours", () => {
  const now = new Date(2026, 11, 1, 9, 0).getTime();
  const soon: Reminder = {
    id: 1,
    title: "Stretch",
    dueAtUtc: new Date(2026, 11, 1, 10, 30).getTime(),
    firedAt: null,
    done: false,
    createdAt: 0,
  };
  expect(nextReminderLabel([soon], now)).toBe("Next: Stretch · 10:30");
  expect(nextReminderLabel([], now)).toBe("Ask anything");
});
