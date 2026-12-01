import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { PublicConfig, Reminder, Tab, Todo } from "./types";

export const setExpanded = (expanded: boolean) =>
  invoke<void>("set_expanded", { expanded });

export const onNotchState = (
  cb: (expanded: boolean) => void,
): Promise<UnlistenFn> =>
  listen<{ expanded: boolean }>("notch://state", (event) =>
    cb(event.payload.expanded),
  );

export const getPublicConfig = () => invoke<PublicConfig>("get_public_config");

export const setLastTab = (tab: Tab) =>
  invoke<void>("set_last_tab", { tab });

export const listTodos = () => invoke<Todo[]>("list_todos");

export const addTodo = (title: string) =>
  invoke<Todo>("add_todo", { title });

export const setTodoDone = (id: number, done: boolean) =>
  invoke<Todo>("set_todo_done", { id, done });

export const deleteTodo = (id: number) =>
  invoke<void>("delete_todo", { id });

export const clearCompletedTodos = () =>
  invoke<void>("clear_completed_todos");

export const onTodosChanged = (cb: () => void): Promise<UnlistenFn> =>
  listen("todos://changed", () => cb());

export const listReminders = () => invoke<Reminder[]>("list_reminders");

export const addReminder = (title: string, localDatetime: string) =>
  invoke<Reminder>("add_reminder", { title, localDatetime });

export const setReminderDone = (id: number, done: boolean) =>
  invoke<Reminder>("set_reminder_done", { id, done });

export const deleteReminder = (id: number) =>
  invoke<void>("delete_reminder", { id });

export const onRemindersChanged = (cb: () => void): Promise<UnlistenFn> =>
  listen("reminders://changed", () => cb());
