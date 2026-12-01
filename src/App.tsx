import { useEffect, useState } from "react";
import { Sparkles, X } from "lucide-react";
import { getPublicConfig, onNotchState, setExpanded, setLastTab } from "./api";
import { PanelHeader } from "./components/PanelHeader";
import { TodosTab } from "./components/TodosTab";
import type { Tab } from "./types";

const TABS: Tab[] = ["chat", "todos", "reminders", "settings"];

function isTab(value: string): value is Tab {
  return (TABS as string[]).includes(value);
}

function TabPlaceholder({ tab }: { tab: Tab }) {
  const copy: Record<Exclude<Tab, "todos">, string> = {
    chat: "Chat is coming next.",
    reminders: "Reminders are coming next.",
    settings: "Settings are coming next.",
  };
  return <p className="panel-placeholder">{copy[tab as Exclude<Tab, "todos">]}</p>;
}

function App() {
  const [expanded, setLocalExpanded] = useState(false);
  const [tab, setTab] = useState<Tab>("chat");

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
          <span className="pill-status">Ask anything</span>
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
          {tab === "todos" ? <TodosTab /> : <TabPlaceholder tab={tab} />}
        </div>
      </section>
    </div>
  );
}

export default App;
