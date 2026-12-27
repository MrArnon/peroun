import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  MASK,
  MAX_COMMAND_CHARS,
  MAX_HOOK_TIMEOUT_S,
  MAX_MATCHER_CHARS,
} from "../../src/config/limits";
import {
  api,
  choose,
  expectFixed,
  HOOK_ID,
  hasLine,
  hookEvents,
  hookRow,
  offeredValues,
  overview,
  renderEditor,
  reviewButton,
  reviewDialog,
  saveReview,
  suggestionsFor,
  typeIn,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());
vi.mock("../../src/config/ConfigDiffSlot", async () => (await import("./helpers")).diffSlotMock());

beforeEach(async () => (await import("./helpers")).resetApi());
afterEach(cleanup);

const ADD = { kind: "add", target: { level: "user", folder: null }, event: "PreToolUse" } as const;

const eventField = () => screen.getByLabelText(/^event/i);
const matcherField = () => screen.queryByLabelText(/^matcher/i);
const commandField = () => screen.getByLabelText(/^command/i);
const timeoutField = () => screen.getByLabelText(/^timeout/i);

test("hook_form_fields_by_event", async () => {
  await renderEditor(ADD);
  const event = eventField();
  const offered = Array.from((event as HTMLSelectElement).options).map((o) => o.value);
  for (const { name } of hookEvents()) {
    expect(offered.some((v) => v === name) || hasLine(name)).toBe(true);
  }
  choose(event, "PreToolUse");
  await waitFor(() => expect(matcherField()).not.toBeNull());
  const suggestions = suggestionsFor("PreToolUse");
  expect(suggestions.length).toBeGreaterThan(0);
  for (const s of suggestions) expect(offeredValues()).toContain(s);

  choose(eventField(), "Stop");
  await waitFor(() => expect(matcherField()).toBeNull());
  expect(suggestionsFor("Stop")).toEqual([]);

  choose(eventField(), "PreToolUse");
  await waitFor(() => expect(matcherField()).not.toBeNull());
});

async function validAdd() {
  await renderEditor(ADD);
  choose(eventField(), "PreToolUse");
  const matcher = await waitFor(() => {
    const m = matcherField();
    if (!m) throw new Error("no matcher field");
    return m;
  });
  typeIn(matcher, "Bash");
  typeIn(commandField(), "echo fake-hook");
  typeIn(timeoutField(), "");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  return matcher;
}

test("hook_form_checks_limits", async () => {
  const matcher = await validAdd();

  typeIn(commandField(), "x".repeat(MAX_COMMAND_CHARS + 1));
  await waitFor(() => expect(reviewButton()).toBeDisabled());
  typeIn(commandField(), "x".repeat(MAX_COMMAND_CHARS));
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  typeIn(commandField(), "echo fake\u0000hook");
  await waitFor(() => expect(reviewButton()).toBeDisabled());
  typeIn(commandField(), "");
  await waitFor(() => expect(reviewButton()).toBeDisabled());
  typeIn(commandField(), "echo fake-hook");
  await waitFor(() => expect(reviewButton()).toBeEnabled());

  typeIn(matcher, "m".repeat(MAX_MATCHER_CHARS + 1));
  await waitFor(() => expect(reviewButton()).toBeDisabled());
  typeIn(matcher, "m".repeat(MAX_MATCHER_CHARS));
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  typeIn(matcher, "Bash");

  typeIn(timeoutField(), "0");
  await waitFor(() => expect(reviewButton()).toBeDisabled());
  typeIn(timeoutField(), String(MAX_HOOK_TIMEOUT_S + 1));
  await waitFor(() => expect(reviewButton()).toBeDisabled());
  typeIn(timeoutField(), String(MAX_HOOK_TIMEOUT_S));
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  typeIn(timeoutField(), "");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  expect(api.configHookEdit).not.toHaveBeenCalled();

  fireEvent.click(reviewButton());
  await waitFor(() =>
    expect(api.configHookEdit).toHaveBeenCalledWith(
      expect.objectContaining({ level: "user" }),
      { event: "PreToolUse", matcher: "Bash", command: "echo fake-hook", timeout: null },
      null,
    ),
  );
  await reviewDialog();
});

const EDIT = { kind: "edit", hookId: HOOK_ID } as const;

test("editing_fixes_event_and_matcher", async () => {
  await renderEditor(EDIT);
  await waitFor(() => expect(commandField()).toHaveValue("echo fake-hook"));
  expectFixed(/^level/i, /user/i);
  expectFixed(/^event/i, /PreToolUse/);
  expectFixed(/^matcher/i, /Bash/);
  expect(hasLine("To move a hook, add a new one and remove this one")).toBe(true);
  expect(String((timeoutField() as HTMLInputElement).value)).toBe("30");

  typeIn(commandField(), "echo fake-changed");
  typeIn(timeoutField(), "45");
  fireEvent.click(reviewButton());
  await waitFor(() =>
    expect(api.configHookEdit).toHaveBeenCalledWith(
      expect.objectContaining({ level: "user" }),
      { event: "PreToolUse", matcher: "Bash", command: "echo fake-changed", timeout: 45 },
      HOOK_ID,
    ),
  );
  await reviewDialog();
});

const HIDDEN = overview({
  hooks: [hookRow({ command: `deploy --token ${MASK}`, commandHidden: true })],
});
const HIDDEN_LINE = "Hidden; leave empty to keep the command, or type a new one in full";

test("hidden_commands_are_kept", async () => {
  const first = await renderEditor(EDIT, HIDDEN);
  await waitFor(() => expect(hasLine(HIDDEN_LINE)).toBe(true));
  expect(commandField()).toHaveValue("");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  fireEvent.click(reviewButton());
  await waitFor(() =>
    expect(api.configHookEdit).toHaveBeenCalledWith(
      expect.objectContaining({ level: "user" }),
      { event: "PreToolUse", matcher: "Bash", command: null, timeout: 30 },
      HOOK_ID,
    ),
  );
  await saveReview();
  await waitFor(() => expect(first.onDone).toHaveBeenCalledWith(true));
  cleanup();
  api.configHookEdit.mockClear();

  await renderEditor(EDIT, HIDDEN);
  typeIn(commandField(), `echo fake ${MASK}`);
  await waitFor(() => expect(reviewButton()).toBeDisabled());
  typeIn(commandField(), "echo fake-new-command --all");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  fireEvent.click(reviewButton());
  await waitFor(() =>
    expect(api.configHookEdit).toHaveBeenCalledWith(
      expect.objectContaining({ level: "user" }),
      { event: "PreToolUse", matcher: "Bash", command: "echo fake-new-command --all", timeout: 30 },
      HOOK_ID,
    ),
  );
});
