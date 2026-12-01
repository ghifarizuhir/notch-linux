import { useEffect, useState } from "react";
import { Sparkles, X } from "lucide-react";
import { getPublicConfig, onNotchState, setExpanded, setLastTab } from "./api";
import { PanelHeader } from "./components/PanelHeader";
import { RemindersTab } from "./components/RemindersTab";
import { TodosTab } from "./components/TodosTab";
import { useReminders } from "./hooks/useReminders";
import { nextReminderLabel } from "./lib/time";
import type { Tab } from "./types";

const TABS: Tab[] = ["chat", "todos", "reminders", "settings"];

function isTab(value: string): value is Tab {
  return (TABS as string[]).includes(value);
}

function TabPlaceholder({ tab }: { tab: Tab }) {
  const copy: Record<"chat" | "settings", string> = {
    chat: "Chat is coming next.",
    settings: "Settings are coming next.",
  };
  return <p className="panel-placeholder">{copy[tab as "chat" | "settings"]}</p>;
}

function App() {
  const [expanded, setLocalExpanded] = useState(false);
  const [tab, setTab] = useState<Tab>("chat");
  const [now, setNow] = useState(() => Date.now());
  const reminders = useReminders();

  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    onNotchState((next) => setLocalExpanded(next)).then((off) => {
      if (cancelled) {
        off();
      } else {
        unlisten = off;
      }
    });

    getPublicConfig()
      .then((config) => {
        if (!cancelled && isTab(config.lastTab)) setTab(config.lastTab);
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && expanded) {
        setLocalExpanded(false);
        void setExpanded(false);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [expanded]);

  const expand = () => {
    setLocalExpanded(true);
    void setExpanded(true);
  };

  const collapse = () => {
    setLocalExpanded(false);
    void setExpanded(false);
  };

  const changeTab = (next: Tab) => {
    setTab(next);
    void setLastTab(next);
  };

  if (!expanded) {
    return (
      <div className="notch-root">
        <button
          className="pill"
          type="button"
          aria-label="Ask anything"
          onClick={expand}
        >
          <Sparkles className="pill-spark" size={15} aria-hidden="true" />
          <span className="pill-status">
            {nextReminderLabel(reminders.reminders, now)}
          </span>
        </button>
      </div>
    );
  }

  return (
    <div className="notch-root expanded">
      <section className="panel" aria-label="Notch assistant">
        <header className="panel-header">
          <div className="wordmark">
            <Sparkles size={14} aria-hidden="true" />
            <span>Notch</span>
          </div>
          <PanelHeader
            active={tab}
            onChange={changeTab}
            onSettings={() => changeTab("settings")}
          />
          <button
            className="icon-button"
            type="button"
            aria-label="Close notch"
            onClick={collapse}
          >
            <X size={15} aria-hidden="true" />
          </button>
        </header>
        <div className="panel-content">
          {tab === "todos" ? (
            <TodosTab />
          ) : tab === "reminders" ? (
            <RemindersTab
              reminders={reminders.reminders}
              now={now}
              loading={reminders.loading}
              error={reminders.error}
              onAdd={reminders.add}
              onToggle={reminders.toggle}
              onDelete={reminders.remove}
            />
          ) : (
            <TabPlaceholder tab={tab} />
          )}
        </div>
      </section>
    </div>
  );
}

export default App;
