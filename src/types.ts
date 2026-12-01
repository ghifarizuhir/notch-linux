export interface NotchState {
  expanded: boolean;
}

export interface PublicConfig {
  hasKey: boolean;
  model: string;
  launchAtLogin: boolean;
  hotkey: string;
  lastTab: Tab;
}

export type Tab = "chat" | "todos" | "reminders" | "settings";

export interface Todo {
  id: number;
  title: string;
  done: boolean;
  createdAt: number;
  completedAt: number | null;
}

export interface Reminder {
  id: number;
  title: string;
  dueAtUtc: number;
  firedAt: number | null;
  done: boolean;
  createdAt: number;
}

export interface Message {
  id: number;
  role: "user" | "assistant" | "note" | string;
  content: string;
  createdAt: number;
}

export interface ActionProposal {
  id: string;
  kind: "addTodo" | "addReminder";
  title: string;
  dueAtLocal: string | null;
  label: string;
}

export interface ModelInfo {
  id: string;
  name: string;
  contextLength: number;
  promptPrice: string;
  completionPrice: string;
}
