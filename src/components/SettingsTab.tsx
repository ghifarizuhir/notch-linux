import { useState, type FormEvent } from "react";
import { Check, ExternalLink, KeyRound, Search } from "lucide-react";
import type { ModelInfo, PublicConfig } from "../types";
import { formatPrice } from "../lib/models";

interface SettingsTabProps {
  config: PublicConfig | null;
  models: ModelInfo[];
  loadingModels: boolean;
  modelsError: string | null;
  onSaveKey: (key: string) => Promise<void> | void;
  onClearKey: () => Promise<void> | void;
  onSaveModel: (model: string) => Promise<void> | void;
  onOpenKeyPage: () => void;
  onReloadModels?: () => void;
  onSetLaunchAtLogin?: (enabled: boolean) => Promise<void> | void;
}

function contextLabel(length: number): string {
  if (length <= 0) return "unknown context";
  if (length >= 1_000_000) return `${Math.round(length / 100_000) / 10}M ctx`;
  return `${Math.round(length / 1000)}k ctx`;
}

export function SettingsTab({
  config,
  models,
  loadingModels,
  modelsError,
  onSaveKey,
  onClearKey,
  onSaveModel,
  onOpenKeyPage,
  onReloadModels,
  onSetLaunchAtLogin,
}: SettingsTabProps) {
  const [key, setKey] = useState("");
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  if (!config) {
    return (
      <div className="tab-body">
        <p className="muted">Loading settings…</p>
      </div>
    );
  }

  const submitKey = async (event: FormEvent) => {
    event.preventDefault();
    const trimmed = key.trim();
    if (!trimmed || busy) return;
    setBusy(true);
    try {
      await onSaveKey(trimmed);
      setKey("");
      setNotice("Key saved.");
    } catch (cause) {
      setNotice(String(cause));
    } finally {
      setBusy(false);
    }
  };

  const clearKey = async () => {
    setBusy(true);
    try {
      await onClearKey();
      setNotice("Key removed.");
    } catch (cause) {
      setNotice(String(cause));
    } finally {
      setBusy(false);
    }
  };

  const chooseModel = async (id: string) => {
    if (id === config.model) return;
    try {
      await onSaveModel(id);
      setNotice(`Using ${id}.`);
    } catch (cause) {
      setNotice(String(cause));
    }
  };

  const needle = query.trim().toLowerCase();
  const filtered = models.filter(
    (model) =>
      !needle ||
      model.name.toLowerCase().includes(needle) ||
      model.id.toLowerCase().includes(needle),
  );

  return (
    <div className="tab-body settings-tab">
      <section className="settings-section">
        <h3>
          <KeyRound size={13} aria-hidden="true" />
          OpenRouter
        </h3>
        <form onSubmit={submitKey}>
          <label className="field-label" htmlFor="api-key">
            API key
          </label>
          <div className="key-row">
            <input
              id="api-key"
              className="text-input"
              type="password"
              aria-label="API key"
              autoComplete="off"
              placeholder={
                config.hasKey ? "Key saved — type to replace" : "sk-or-v1-…"
              }
              value={key}
              onChange={(event) => setKey(event.currentTarget.value)}
            />
            <button
              type="submit"
              className="secondary-button"
              aria-label="Save key"
              disabled={!key.trim() || busy}
            >
              Save
            </button>
            {config.hasKey ? (
              <button
                type="button"
                className="text-button"
                aria-label="Clear key"
                disabled={busy}
                onClick={() => void clearKey()}
              >
                Clear
              </button>
            ) : null}
          </div>
        </form>
        <p className="hint">
          {config.hasKey
            ? "A key is saved. It is never shown again."
            : "No key saved yet."}{" "}
          <button
            type="button"
            className="link-button"
            onClick={onOpenKeyPage}
          >
            Get a key <ExternalLink size={11} aria-hidden="true" />
          </button>
        </p>
        {notice ? <p className="settings-note">{notice}</p> : null}
      </section>

      <section className="settings-section">
        <h3>Model</h3>
        <p className="hint">
          Current: <code>{config.model}</code>
        </p>
        <div className="model-search">
          <Search size={13} aria-hidden="true" />
          <input
            className="model-search-input"
            type="search"
            aria-label="Search models"
            placeholder="Search models…"
            value={query}
            onChange={(event) => setQuery(event.currentTarget.value)}
          />
        </div>
        <div className="model-list" role="listbox" aria-label="Models">
          {loadingModels ? <p className="muted">Loading models…</p> : null}
          {modelsError ? (
            <p className="inline-error">
              {modelsError}{" "}
              {onReloadModels ? (
                <button
                  type="button"
                  className="text-button"
                  onClick={onReloadModels}
                >
                  Retry
                </button>
              ) : null}
            </p>
          ) : null}
          {!loadingModels && !modelsError && filtered.length === 0 ? (
            <p className="muted">No matching models.</p>
          ) : null}
          {filtered.slice(0, 300).map((model) => {
            const selected = model.id === config.model;
            return (
              <button
                key={model.id}
                type="button"
                role="option"
                aria-selected={selected}
                className={`model-row${selected ? " selected" : ""}`}
                onClick={() => void chooseModel(model.id)}
              >
                <span className="model-name">
                  {selected ? <Check size={12} aria-hidden="true" /> : null}
                  {model.name}
                </span>
                <span className="model-meta">
                  {model.id} · {contextLabel(model.contextLength)} ·{" "}
                  {formatPrice(model.promptPrice)} in /{" "}
                  {formatPrice(model.completionPrice)} out
                </span>
              </button>
            );
          })}
        </div>
      </section>

      <section className="settings-section">
        <h3>Startup</h3>
        {onSetLaunchAtLogin ? (
          <label className="toggle-row">
            <span>Start Notch at login</span>
            <input
              type="checkbox"
              aria-label="Start at login"
              checked={config.launchAtLogin}
              onChange={(event) =>
                void onSetLaunchAtLogin(event.currentTarget.checked)
              }
            />
          </label>
        ) : null}
        <p className="hint">
          Applies to installed builds; dev builds skip autostart.
        </p>
      </section>

      <section className="settings-section">
        <h3>Shortcut</h3>
        <p className="hint">
          Open Notch from anywhere with <kbd>{config.hotkey}</kbd>
        </p>
      </section>
    </div>
  );
}
