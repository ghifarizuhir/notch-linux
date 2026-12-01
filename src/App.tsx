import { useEffect, useRef, useState } from "react";
import { Sparkles, X } from "lucide-react";
import {
  clearApiKey,
  fetchModels,
  getPublicConfig,
  onFocusChat,
  onNotchState,
  onOpenSettings,
  openExternal,
  saveApiKey,
  saveModel,
  setExpanded,
  setLastTab,
  setLaunchAtLogin,
} from "./api";
import { ChatTab } from "./components/ChatTab";
import { PanelHeader } from "./components/PanelHeader";
import { RemindersTab } from "./components/RemindersTab";
import { SettingsTab } from "./components/SettingsTab";
import { TodosTab } from "./components/TodosTab";
import { useChat } from "./hooks/useChat";
import { useReminders } from "./hooks/useReminders";
import { nextReminderLabel } from "./lib/time";
import type { ModelInfo, PublicConfig, Tab } from "./types";

const TABS: Tab[] = ["chat", "todos", "reminders", "settings"];

function isTab(value: string): value is Tab {
  return (TABS as string[]).includes(value);
}

function App() {
  const [expanded, setLocalExpanded] = useState(false);
  const [tab, setTab] = useState<Tab>("chat");
  const [config, setConfig] = useState<PublicConfig | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const [focusToken, setFocusToken] = useState(0);
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [loadingModels, setLoadingModels] = useState(false);
  const [modelsError, setModelsError] = useState<string | null>(null);
  const [modelsNonce, setModelsNonce] = useState(0);
  const modelsRequested = useRef(false);
  const tabTouched = useRef(false);
  const reminders = useReminders();
  const chat = useChat();

  useEffect(() => {
    if (tab !== "settings" || modelsRequested.current) return;
    modelsRequested.current = true;
    setLoadingModels(true);
    fetchModels()
      .then((list) => {
        setModels(list);
        setModelsError(null);
      })
      .catch((cause) => setModelsError(String(cause)))
      .finally(() => setLoadingModels(false));
  }, [tab, modelsNonce]);

  const updateKey = async (key: string) => {
    setConfig(await saveApiKey(key));
  };

  const removeKey = async () => {
    setConfig(await clearApiKey());
  };

  const chooseModel = async (model: string) => {
    setConfig(await saveModel(model));
  };

  const updateLaunchAtLogin = async (enabled: boolean) => {
    setConfig(await setLaunchAtLogin(enabled));
  };

  const reloadModels = () => {
    modelsRequested.current = false;
    setModelsError(null);
    setModelsNonce((nonce) => nonce + 1);
  };

  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    Promise.all([
      onFocusChat(() => {
        tabTouched.current = true;
        setTab("chat");
        void setLastTab("chat");
        setFocusToken((token) => token + 1);
      }),
      onOpenSettings(() => {
        tabTouched.current = true;
        setTab("settings");
        void setLastTab("settings");
      }),
    ]).then((offs) => {
      if (cancelled) {
        offs.forEach((off) => off());
      } else {
        unlisteners.push(...offs);
      }
    });

    return () => {
      cancelled = true;
      unlisteners.forEach((off) => off());
    };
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
      .then((loaded) => {
        if (!cancelled) {
          setConfig(loaded);
          if (!tabTouched.current && isTab(loaded.lastTab)) {
            setTab(loaded.lastTab);
          }
        }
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
    tabTouched.current = true;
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
          {tab === "chat" ? (
            <ChatTab
              messages={chat.messages}
              draft={chat.draft}
              streaming={chat.streaming}
              error={chat.error}
              hasKey={config?.hasKey ?? false}
              onSend={chat.send}
              onStop={chat.stop}
              onClear={chat.clear}
              onRetry={chat.retryable ? chat.retry : undefined}
              onOpenSettings={() => changeTab("settings")}
              proposals={chat.proposals}
              busyAction={chat.busyAction}
              onConfirm={chat.confirm}
              onCancel={chat.cancel}
              onOpenLink={openExternal}
              focusToken={focusToken}
            />
          ) : tab === "todos" ? (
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
            <SettingsTab
              config={config}
              models={models}
              loadingModels={loadingModels}
              modelsError={modelsError}
              onSaveKey={updateKey}
              onClearKey={removeKey}
              onSaveModel={chooseModel}
              onOpenKeyPage={() =>
                void openExternal("https://openrouter.ai/keys")
              }
              onReloadModels={reloadModels}
              onSetLaunchAtLogin={updateLaunchAtLogin}
            />
          )}
        </div>
      </section>
    </div>
  );
}

export default App;
