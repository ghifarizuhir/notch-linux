import { render, screen, fireEvent } from "@testing-library/react";
import { vi, test, expect } from "vitest";
import App from "./App";
import * as api from "./api";

vi.mock("./api", () => ({
  setExpanded: vi.fn().mockResolvedValue(undefined),
  onNotchState: vi.fn().mockResolvedValue(() => {}),
  getPublicConfig: vi.fn().mockResolvedValue({
    hasKey: false,
    model: "anthropic/claude-haiku-5.5",
    launchAtLogin: true,
    hotkey: "Ctrl+Shift+Space",
    lastTab: "chat",
  }),
  setLastTab: vi.fn().mockResolvedValue(undefined),
  listReminders: vi.fn().mockResolvedValue([]),
  onRemindersChanged: vi.fn().mockResolvedValue(() => {}),
  addReminder: vi.fn(),
  setReminderDone: vi.fn(),
  deleteReminder: vi.fn(),
  listMessages: vi.fn().mockResolvedValue([]),
  sendChat: vi.fn(),
  retryChat: vi.fn(),
  cancelChat: vi.fn(),
  newChat: vi.fn(),
  onChatDelta: vi.fn().mockResolvedValue(() => {}),
  onChatDone: vi.fn().mockResolvedValue(() => {}),
  onChatError: vi.fn().mockResolvedValue(() => {}),
  onChatActions: vi.fn().mockResolvedValue(() => {}),
  confirmAction: vi.fn(),
  cancelAction: vi.fn(),
  openExternal: vi.fn(),
  fetchModels: vi.fn().mockResolvedValue([]),
  saveApiKey: vi.fn(),
  clearApiKey: vi.fn(),
  saveModel: vi.fn(),
  setLaunchAtLogin: vi.fn(),
  onFocusChat: vi.fn().mockResolvedValue(() => {}),
  onOpenSettings: vi.fn().mockResolvedValue(() => {}),
}));

test("Settings loads the model list and keeps it visible", async () => {
  (api.fetchModels as ReturnType<typeof vi.fn>).mockResolvedValue([
    {
      id: "test/model",
      name: "Model One",
      contextLength: 1000,
      promptPrice: "0.0000001",
      completionPrice: "0.0000005",
    },
  ]);
  render(<App />);
  fireEvent.click(screen.getByRole("button", { name: /ask anything/i }));
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  expect(await screen.findByText("Model One")).toBeInTheDocument();
});

test("clicking the collapsed pill asks Rust to expand the window", () => {
  render(<App />);
  fireEvent.click(screen.getByRole("button", { name: /ask anything/i }));
  expect(api.setExpanded).toHaveBeenCalledWith(true);
});
