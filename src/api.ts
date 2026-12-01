import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ActionProposal,
  Message,
  ModelInfo,
  PublicConfig,
  Reminder,
  Tab,
  Todo,
} from "./types";

export const setExpanded = (expanded: boolean) =>
  invoke<void>("set_expanded", { expanded });

export const onNotchState = (
  cb: (expanded: boolean) => void,
): Promise<UnlistenFn> =>
  listen<{ expanded: boolean }>("notch://state", (event) =>
    cb(event.payload.expanded),
  );

export const getPublicConfig = () => invoke<PublicConfig>("get_public_config");

export const saveApiKey = (key: string) =>
  invoke<PublicConfig>("save_api_key", { key });

export const clearApiKey = () => invoke<PublicConfig>("clear_api_key");

export const saveModel = (model: string) =>
  invoke<PublicConfig>("save_model", { model });

export const setLaunchAtLogin = (enabled: boolean) =>
  invoke<PublicConfig>("set_launch_at_login", { enabled });

export const fetchModels = () => invoke<ModelInfo[]>("fetch_models");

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

export const listMessages = () => invoke<Message[]>("list_messages");

export const sendChat = (content: string) =>
  invoke<void>("send_chat", { content });

export const retryChat = () => invoke<void>("retry_chat");

export const cancelChat = () => invoke<void>("cancel_chat");

export const newChat = () => invoke<void>("new_chat");

export const onChatDelta = (cb: (text: string) => void): Promise<UnlistenFn> =>
  listen<{ text: string }>("chat://delta", (event) => cb(event.payload.text));

export const onChatDone = (
  cb: (cancelled: boolean) => void,
): Promise<UnlistenFn> =>
  listen<{ cancelled: boolean }>("chat://done", (event) =>
    cb(event.payload.cancelled),
  );

export const onChatError = (cb: (message: string) => void): Promise<UnlistenFn> =>
  listen<{ message: string }>("chat://error", (event) =>
    cb(event.payload.message),
  );

export const onChatActions = (
  cb: (proposals: ActionProposal[]) => void,
): Promise<UnlistenFn> =>
  listen<{ proposals: ActionProposal[] }>("chat://actions", (event) =>
    cb(event.payload.proposals),
  );

export const onFocusChat = (cb: () => void): Promise<UnlistenFn> =>
  listen("notch://focus-chat", () => cb());

export const onOpenSettings = (cb: () => void): Promise<UnlistenFn> =>
  listen("notch://open-settings", () => cb());

export const confirmAction = (id: string) =>
  invoke<Message>("confirm_action", { id });

export const cancelAction = (id: string) =>
  invoke<void>("cancel_action", { id });

export const openExternal = (url: string) =>
  invoke<void>("open_external", { url });
