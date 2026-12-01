import { useState, type FormEvent } from "react";
import { Bell, Plus } from "lucide-react";
import type { Reminder } from "../types";
import { defaultReminderInput, groupReminders } from "../lib/time";
import { ReminderRow } from "./ReminderRow";

interface RemindersTabProps {
  reminders: Reminder[];
  now: number;
  loading: boolean;
  error: string | null;
  onAdd: (title: string, localDatetime: string) => Promise<void> | void;
  onToggle: (id: number, done: boolean) => void;
  onDelete: (id: number) => void;
}

export function RemindersTab({
  reminders,
  now,
  loading,
  error,
  onAdd,
  onToggle,
  onDelete,
}: RemindersTabProps) {
  const [title, setTitle] = useState("");
  const [datetime, setDatetime] = useState(() =>
    defaultReminderInput(new Date(now)),
  );
  const [submitting, setSubmitting] = useState(false);

  const groups = groupReminders(reminders, now);
  const total = groups.overdue.length + groups.today.length + groups.upcoming.length;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!title.trim() || !datetime || submitting) return;
    setSubmitting(true);
    try {
      await onAdd(title, datetime);
      setTitle("");
    } catch {
      // The hook renders the failure; keep the typed title for a retry.
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="tab-body">
      <form className="reminder-add" onSubmit={submit}>
        <input
          className="text-input"
          value={title}
          onChange={(event) => setTitle(event.currentTarget.value)}
          placeholder="Remind me to…"
          aria-label="Reminder title"
        />
        <div className="reminder-add-row">
          <input
            className="text-input datetime-input"
            type="datetime-local"
            value={datetime}
            onChange={(event) => setDatetime(event.currentTarget.value)}
            aria-label="Reminder time"
          />
          <button
            type="submit"
            className="primary-button"
            aria-label="Add reminder"
            disabled={!title.trim() || !datetime || submitting}
          >
            <Plus size={15} aria-hidden="true" />
          </button>
        </div>
      </form>

      {error ? <p className="inline-error">{error}</p> : null}

      <div className="reminder-groups">
        {loading ? <p className="muted">Loading…</p> : null}

        {!loading && total === 0 ? (
          <div className="empty-state">
            <Bell size={22} aria-hidden="true" />
            <p>No reminders yet.</p>
          </div>
        ) : null}

        {groups.overdue.length > 0 ? (
          <section className="reminder-group overdue">
            <h3>Overdue</h3>
            {groups.overdue.map((reminder) => (
              <ReminderRow
                key={reminder.id}
                reminder={reminder}
                now={now}
                overdue
                onToggle={onToggle}
                onDelete={onDelete}
              />
            ))}
          </section>
        ) : null}

        {groups.today.length > 0 ? (
          <section className="reminder-group">
            <h3>Today</h3>
            {groups.today.map((reminder) => (
              <ReminderRow
                key={reminder.id}
                reminder={reminder}
                now={now}
                onToggle={onToggle}
                onDelete={onDelete}
              />
            ))}
          </section>
        ) : null}

        {groups.upcoming.length > 0 ? (
          <section className="reminder-group">
            <h3>Upcoming</h3>
            {groups.upcoming.map((reminder) => (
              <ReminderRow
                key={reminder.id}
                reminder={reminder}
                now={now}
                onToggle={onToggle}
                onDelete={onDelete}
              />
            ))}
          </section>
        ) : null}
      </div>
    </div>
  );
}
