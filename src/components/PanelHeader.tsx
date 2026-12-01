import { Bell, ListTodo, MessageCircle, Settings } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { Tab } from "../types";

interface PanelHeaderProps {
  active: Tab;
  onChange: (tab: Tab) => void;
  onSettings: () => void;
}

const TABS: Array<{ id: Tab; label: string; icon: LucideIcon }> = [
  { id: "chat", label: "Chat", icon: MessageCircle },
  { id: "todos", label: "To-dos", icon: ListTodo },
  { id: "reminders", label: "Reminders", icon: Bell },
];

export function PanelHeader({ active, onChange, onSettings }: PanelHeaderProps) {
  return (
    <div className="panel-tabs" role="tablist" aria-label="Notch sections">
      {TABS.map(({ id, label, icon: Icon }) => (
        <button
          key={id}
          type="button"
          role="tab"
          aria-selected={active === id}
          className={`tab${active === id ? " active" : ""}`}
          onClick={() => onChange(id)}
        >
          <Icon size={13} aria-hidden="true" />
          <span>{label}</span>
        </button>
      ))}
      <button
        type="button"
        className={`tab tab-icon${active === "settings" ? " active" : ""}`}
        aria-label="Settings"
        aria-selected={active === "settings"}
        onClick={onSettings}
      >
        <Settings size={14} aria-hidden="true" />
      </button>
    </div>
  );
}
