import { screen, waitFor } from "@testing-library/react";
import { vi } from "vitest";
import { SAMPLE } from "../config-hooks/helpers";

export const api = {
  configOverview: vi.fn(),
  configStamps: vi.fn(),
  configPreview: vi.fn(),
  configSave: vi.fn(),
  configOpen: vi.fn(),
  configCheck: vi.fn(),
  configNew: vi.fn(),
  configDelete: vi.fn(),
  configBackups: vi.fn(),
  configRestore: vi.fn(),
  configForgetBackups: vi.fn(),
  configPickFolder: vi.fn(),
  configHookEdit: vi.fn(),
  configHookRemove: vi.fn(),
  configHookSetOn: vi.fn(),
  configHookSample: vi.fn(),
  configHookRun: vi.fn(),
  configPluginItems: vi.fn(),
  configDeleted: vi.fn(),
  configRestoreDeleted: vi.fn(),
  configSampleSessions: vi.fn(),
  configSessionSample: vi.fn(),
  configMoveKey: vi.fn(),
  configOtherAgents: vi.fn(),
  configOtherText: vi.fn(),
};

export const configApiMock = () => api;

export const SETTINGS_ID = "cfg-settings-user";
export const MOVE_PREVIEW_ID = "fake-preview-move";
export const PROFILE = "fake-profile";

export const SESSIONS = [
  { key: "fake-session-key-1", label: "fake-folder-a 0000aaaa" },
  { key: "fake-session-key-2", label: "fake-folder-b 0000bbbb" },
];

export const SESSION_SAMPLE = JSON.stringify(
  {
    session_id: "11111111-1111-4111-8111-111111111111",
    transcript_path: "<scratch>/transcript.jsonl",
    cwd: "<scratch>",
    hook_event_name: "PreToolUse",
    tool_name: "Bash",
    tool_input: { command: "echo fake-from-session" },
  },
  null,
  2,
);

export const PATTERN_NOTE = "This matcher is a pattern; the newest call was taken";

export function resetApi() {
  for (const fn of Object.values(api)) {
    fn.mockReset();
    fn.mockRejectedValue(new Error("fake: not expected in this test"));
  }
  api.configStamps.mockResolvedValue("fake-stamp");
  api.configBackups.mockResolvedValue([]);
  api.configHookSample.mockResolvedValue(SAMPLE);
  api.configSampleSessions.mockResolvedValue(SESSIONS);
  api.configSessionSample.mockResolvedValue({ sample: SESSION_SAMPLE, note: null });
}

export const sampleSelect = () => screen.findByRole("combobox", { name: "Sample" });

export const optionTexts = (select: HTMLElement) =>
  Array.from((select as HTMLSelectElement).options).map((o) => (o.textContent ?? "").trim());

export function sampleFieldNow(): HTMLTextAreaElement {
  const field = screen
    .getAllByRole("textbox")
    .find((t) => (t as HTMLTextAreaElement).value.includes('"hook_event_name"'));
  if (!field) throw new Error("no sample field");
  return field as HTMLTextAreaElement;
}

export const sampleField = () => waitFor(sampleFieldNow);

export const runButton = () =>
  screen.queryByRole("button", { name: /^run$/i }) ??
  screen.getByRole("button", { name: /running/i });

export function setPlatform(platform: "MacIntel" | "Win32") {
  return vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
}
