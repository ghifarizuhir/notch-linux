import { useCallback, useEffect, useState } from "react";
import {
  addReminder,
  deleteReminder,
  listReminders,
  onRemindersChanged,
  setReminderDone,
} from "../api";
import type { Reminder } from "../types";

export interface RemindersState {
  reminders: Reminder[];
  loading: boolean;
  error: string | null;
  add: (title: string, localDatetime: string) => Promise<void>;
  toggle: (id: number, done: boolean) => Promise<void>;
  remove: (id: number) => Promise<void>;
}

export function useReminders(): RemindersState {
  const [reminders, setReminders] = useState<Reminder[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setReminders(await listReminders());
      setError(null);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    onRemindersChanged(() => void load()).then((off) => {
      if (cancelled) off();
      else unlisten = off;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [load]);

  const add = useCallback(
    async (title: string, localDatetime: string) => {
      await addReminder(title, localDatetime);
      await load();
    },
    [load],
  );

  const toggle = useCallback(
    async (id: number, done: boolean) => {
      try {
        await setReminderDone(id, done);
        await load();
      } catch (cause) {
        setError(String(cause));
      }
    },
    [load],
  );

  const remove = useCallback(
    async (id: number) => {
      try {
        await deleteReminder(id);
        await load();
      } catch (cause) {
        setError(String(cause));
      }
    },
    [load],
  );

  return { reminders, loading, error, add, toggle, remove };
}
