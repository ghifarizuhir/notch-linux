import type { Reminder } from "../types";

const MINUTE = 60_000;
const DAY = 86_400_000;
const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
];

const pad = (value: number) => value.toString().padStart(2, "0");

const hhmm = (date: Date) => `${pad(date.getHours())}:${pad(date.getMinutes())}`;

const startOfDay = (date: Date) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();

const sameDay = (a: Date, b: Date) => startOfDay(a) === startOfDay(b);

export function formatDue(dueMs: number, nowMs: number): string {
  const due = new Date(dueMs);
  const now = new Date(nowMs);

  if (Math.floor(dueMs / MINUTE) < Math.floor(nowMs / MINUTE)) {
    return `Overdue · ${hhmm(due)}`;
  }

  const days = Math.round((startOfDay(due) - startOfDay(now)) / DAY);
  if (days === 0) return `Today ${hhmm(due)}`;
  if (days === 1) return `Tomorrow ${hhmm(due)}`;
  if (days > 1 && days <= 7) return `${WEEKDAYS[due.getDay()]} ${hhmm(due)}`;
  return `${MONTHS[due.getMonth()]} ${due.getDate()}, ${hhmm(due)}`;
}

export interface ReminderGroups {
  overdue: Reminder[];
  today: Reminder[];
  upcoming: Reminder[];
}

export function groupReminders(
  reminders: Reminder[],
  nowMs: number,
): ReminderGroups {
  const now = new Date(nowMs);
  const groups: ReminderGroups = { overdue: [], today: [], upcoming: [] };

  for (const reminder of reminders) {
    if (reminder.done) continue;
    const due = new Date(reminder.dueAtUtc);
    if (Math.floor(reminder.dueAtUtc / MINUTE) < Math.floor(nowMs / MINUTE)) {
      groups.overdue.push(reminder);
    } else if (sameDay(due, now)) {
      groups.today.push(reminder);
    } else {
      groups.upcoming.push(reminder);
    }
  }

  const byDue = (a: Reminder, b: Reminder) => a.dueAtUtc - b.dueAtUtc;
  groups.overdue.sort(byDue);
  groups.today.sort(byDue);
  groups.upcoming.sort(byDue);
  return groups;
}

export function defaultReminderInput(now: Date): string {
  const next = new Date(now);
  next.setMinutes(0, 0, 0);
  next.setHours(next.getHours() + 1);
  return `${next.getFullYear()}-${pad(next.getMonth() + 1)}-${pad(next.getDate())}T${pad(next.getHours())}:${pad(next.getMinutes())}`;
}

export function nextReminderLabel(
  reminders: Reminder[],
  nowMs: number,
): string {
  const soon = reminders
    .filter(
      (reminder) =>
        !reminder.done &&
        reminder.dueAtUtc >= nowMs &&
        reminder.dueAtUtc <= nowMs + DAY,
    )
    .sort((a, b) => a.dueAtUtc - b.dueAtUtc);

  if (soon.length === 0) return "Ask anything";
  const next = soon[0];
  return `Next: ${next.title} · ${hhmm(new Date(next.dueAtUtc))}`;
}
