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
