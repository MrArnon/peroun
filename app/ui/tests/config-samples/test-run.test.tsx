import { cleanup, fireEvent, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { NOT_SANDBOX_LINE } from "../../src/config/limits";
import {
  choose,
  codeTexts,
  follows,
  HOOK_ID,
  hasLine,
  hookRun,
  lineEl,
  renderEditor,
  SAMPLE,
  shownText,
  typeIn,
} from "../config-hooks/helpers";
import {
  api,
  optionTexts,
  PATTERN_NOTE,
  runButton,
  SESSION_SAMPLE,
  SESSIONS,
  sampleField,
  sampleFieldNow,
  sampleSelect,
  setPlatform,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());
vi.mock("../../src/config/ConfigDiffSlot", async () =>
  (await import("../config-hooks/helpers")).diffSlotMock(),
);

beforeEach(async () => (await import("./helpers")).resetApi());
afterEach(cleanup);

const RUN = { kind: "run", hookId: HOOK_ID } as const;

async function openPanel() {
  await renderEditor(RUN);
  await waitFor(() => expect(api.configSampleSessions).toHaveBeenCalledWith(HOOK_ID));
  const select = await sampleSelect();
  const field = await sampleField();
  await waitFor(() => expect(field.value).toBe(SAMPLE));
  return select;
}

async function runAndSend(text: string) {
  await waitFor(() => expect(runButton()).toBeEnabled());
  fireEvent.click(runButton());
  await waitFor(() => expect(api.configHookRun).toHaveBeenCalledTimes(1));
  expect(api.configHookRun).toHaveBeenCalledWith(HOOK_ID, text);
}

test("sample_source_lists_sessions", async () => {
  const select = await openPanel();
  expect(select.tagName).toBe("SELECT");
  await waitFor(() =>
    expect(optionTexts(select)).toEqual(["Recorded", ...SESSIONS.map((s) => s.label)]),
  );
  expect(follows(select, await sampleField())).toBe(true);
  expect(api.configSessionSample).not.toHaveBeenCalled();
  cleanup();

  api.configSampleSessions.mockReset();
  api.configSampleSessions.mockResolvedValue([]);
  const none = await openPanel();
  await waitFor(() => expect(optionTexts(none)).toEqual(["Recorded"]));
});

test("choosing_a_session_fills_the_sample", async () => {
  api.configHookRun.mockResolvedValue(hookRun());
  api.configSessionSample.mockResolvedValue({ sample: SESSION_SAMPLE, note: PATTERN_NOTE });
  const select = await openPanel();
  await waitFor(() => expect(optionTexts(select)).toContain(SESSIONS[1].label));
  choose(select, SESSIONS[1].label);
  await waitFor(() =>
    expect(api.configSessionSample).toHaveBeenCalledWith(HOOK_ID, SESSIONS[1].key),
  );
  await waitFor(() => expect(sampleFieldNow().value).toBe(SESSION_SAMPLE));
  await waitFor(() => expect(hasLine(PATTERN_NOTE)).toBe(true));
  const note = lineEl(PATTERN_NOTE);
  if (note) expect(follows(await sampleField(), note)).toBe(true);
  await runAndSend(SESSION_SAMPLE);

  api.configHookRun.mockClear();
  const edited = SESSION_SAMPLE.replace("echo fake-from-session", "echo fake-edited");
  typeIn(await sampleField(), edited);
  await runAndSend(edited);

  choose(await sampleSelect(), "Recorded");
  await waitFor(() => expect(sampleFieldNow().value).toBe(SAMPLE));
});

const NOTHING_LINE = "This session has nothing to sample for PreToolUse yet";

test("sample_errors_keep_the_recorded_sample", async () => {
  api.configHookRun.mockResolvedValue(hookRun());
  api.configSessionSample.mockRejectedValue(new Error(NOTHING_LINE));
  const select = await openPanel();
  await waitFor(() => expect(optionTexts(select)).toContain(SESSIONS[0].label));
  choose(select, SESSIONS[0].label);
  await waitFor(() =>
    expect(api.configSessionSample).toHaveBeenCalledWith(HOOK_ID, SESSIONS[0].key),
  );
  await waitFor(() => expect(hasLine(NOTHING_LINE)).toBe(true));
  const line = lineEl(NOTHING_LINE);
  if (line) expect(follows(await sampleSelect(), line)).toBe(true);
  expect((await sampleField()).value).toBe(SAMPLE);
  await runAndSend(SAMPLE);
});

test("run_result_names_the_shell", async () => {
  for (const platform of ["Win32", "MacIntel"] as const) {
    const spy = setPlatform(platform);
    api.configHookRun.mockReset();
    api.configHookRun.mockResolvedValue(hookRun({ code: 7, outcome: "error", shell: "pwsh.exe" }));
    await openPanel();
    expect(hasLine(NOT_SANDBOX_LINE)).toBe(true);
    await runAndSend(SAMPLE);
    await waitFor(() => expect(shownText()).toMatch(/Shell:\s*pwsh\.exe/));
    expect(codeTexts()).toContain("pwsh.exe");
    const shown = shownText();
    const code = shown.search(/\bcode\D{0,6}7\b/i);
    expect(code).toBeGreaterThan(-1);
    expect(shown.indexOf("Shell:")).toBeLessThan(code);
    expect(hasLine(NOT_SANDBOX_LINE)).toBe(true);
    spy.mockRestore();
    cleanup();
  }
});
