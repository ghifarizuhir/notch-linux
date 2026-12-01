import { Trash2 } from "lucide-react";
import type { Reminder } from "../types";
import { formatDue } from "../lib/time";

interface ReminderRowProps {
  reminder: Reminder;
  now: number;
  overdue?: boolean;
  onToggle: (id: number, done: boolean) => void;
  onDelete: (id: number) => void;
}

export function ReminderRow({
  reminder,
  now,
  overdue = false,
  onToggle,
  onDelete,
}: ReminderRowProps) {
  return (
    <div className={`todo-row reminder-row${reminder.done ? " done" : ""}`}>
      <input
        type="checkbox"
        className="todo-check"
        aria-label={reminder.title}
        checked={reminder.done}
        onChange={() => onToggle(reminder.id, !reminder.done)}
      />
      <span className="todo-title">{reminder.title}</span>
      <span className={`reminder-due${overdue ? " overdue" : ""}`}>
        {formatDue(reminder.dueAtUtc, now)}
      </span>
      <button
        type="button"
        className="row-action"
        aria-label={`Delete ${reminder.title}`}
        onClick={() => onDelete(reminder.id)}
      >
        <Trash2 size={13} aria-hidden="true" />
      </button>
    </div>
  );
}
