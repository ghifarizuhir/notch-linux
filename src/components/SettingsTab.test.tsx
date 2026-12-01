import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { SettingsTab } from "./SettingsTab";
import type { PublicConfig } from "../types";

const config: PublicConfig = {
  hasKey: true,
  model: "a/with-tools",
  launchAtLogin: true,
  hotkey: "Ctrl+Shift+Space",
  lastTab: "settings",
};

test("saves a key without echoing it", () => {
  const onSaveKey = vi.fn();
  render(
    <SettingsTab
      config={config}
      models={[]}
      loadingModels={false}
      modelsError={null}
      onSaveKey={onSaveKey}
      onClearKey={vi.fn()}
      onSaveModel={vi.fn()}
      onOpenKeyPage={vi.fn()}
    />,
  );
  expect(screen.getByPlaceholderText(/key saved/i)).toBeInTheDocument();
  const input = screen.getByLabelText(/api key/i);
  expect(input).toHaveValue("");
  fireEvent.change(input, { target: { value: "sk-or-new" } });
  fireEvent.click(screen.getByRole("button", { name: /save key/i }));
  expect(onSaveKey).toHaveBeenCalledWith("sk-or-new");
});
