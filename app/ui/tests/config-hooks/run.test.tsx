import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MAX_SAMPLE_BYTES, NOT_SANDBOX_LINE } from "../../src/config/limits";
import type { HookRun } from "../../src/config/types";
import {
  api,
  codeTexts,
  deferred,
  follows,
  HOOK_ID,
  hasLine,
  hookRow,
  hookRun,
  lineEl,
  OFF_ID,
  overview,
  renderEditor,
  SAMPLE,
  shownText,
  typeIn,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());
vi.mock("../../src/config/ConfigDiffSlot", async () => (await import("./helpers")).diffSlotMock());

beforeEach(async () => (await import("./helpers")).resetApi());
afterEach(cleanup);

const RUN = { kind: "run", hookId: HOOK_ID } as const;
const RUN_LINE =
  "The command runs as you, starting in an empty scratch folder, for at most 60 seconds, " +
  "with this input and without Peroun's keys. You will be asked to confirm it.";

const runButton = () =>
  screen.queryByRole("button", { name: /^run$/i }) ??
  screen.getByRole("button", { name: /running/i });

const sampleField = () =>
  waitFor(() => {
    const field = screen
      .getAllByRole("textbox")
      .find((t) => (t as HTMLTextAreaElement).value.includes('"hook_event_name"'));
    if (!field) throw new Error("no sample field");
    return field as HTMLTextAreaElement;
  });

function titled(name: string) {
  return (
    screen.queryByRole("heading", { name }) ??
    screen.queryByRole("dialog", { name }) ??
    screen.queryByRole("region", { name }) ??
    screen.queryByRole("group", { name })
  );
}

async function openPanel(ov = overview()) {
  const done = await renderEditor(RUN, ov);
  await waitFor(() => expect(titled("Test run")).not.toBeNull());
  return done;
}

async function runWith(result: HookRun | null) {
  api.configHookRun.mockResolvedValue(result);
  await openPanel();
  await sampleField();
  await waitFor(() => expect(runButton()).toBeEnabled());
  fireEvent.click(runButton());
  await waitFor(() => expect(api.configHookRun).toHaveBeenCalledTimes(1));
}

test("test_run_panel_shows_sample", async () => {
  await openPanel();
  await waitFor(() => expect(api.configHookSample).toHaveBeenCalledWith(HOOK_ID));
  expect((await sampleField()).value).toBe(SAMPLE);
  expect(shownText()).toContain("PreToolUse");
  expect(shownText()).toContain("Bash");
  expect(codeTexts().some((t) => t.includes("echo fake-hook"))).toBe(true);
  expect(runButton()).toBeEnabled();
  expect(api.configHookRun).not.toHaveBeenCalled();
});

test("sample_must_parse", async () => {
  await openPanel();
  const field = await sampleField();
  await waitFor(() => expect(runButton()).toBeEnabled());

  typeIn(field, "[1, 2]");
  await waitFor(() => expect(runButton()).toBeDisabled());
  typeIn(field, "{ not json");
  await waitFor(() => expect(runButton()).toBeDisabled());

  const fits = `{"a":"${"x".repeat(MAX_SAMPLE_BYTES - 8)}"}`;
  expect(new TextEncoder().encode(fits).length).toBe(MAX_SAMPLE_BYTES);
  typeIn(field, fits);
  await waitFor(() => expect(runButton()).toBeEnabled());
  typeIn(field, `{"a":"${"x".repeat(MAX_SAMPLE_BYTES - 7)}"}`);
  await waitFor(() => expect(runButton()).toBeDisabled());
  const wide = `{"a":"${"é".repeat((MAX_SAMPLE_BYTES - 6) / 2)}"}`;
  expect(wide.length).toBeLessThan(MAX_SAMPLE_BYTES);
  expect(new TextEncoder().encode(wide).length).toBeGreaterThan(MAX_SAMPLE_BYTES);
  typeIn(field, wide);
  await waitFor(() => expect(runButton()).toBeDisabled());
  expect(api.configHookRun).not.toHaveBeenCalled();

  typeIn(field, '{"fake": true}');
  await waitFor(() => expect(runButton()).toBeEnabled());
  fireEvent.click(runButton());
  await waitFor(() => expect(api.configHookRun).toHaveBeenCalledWith(HOOK_ID, '{"fake": true}'));
});

test("run_panel_says_it_is_not_a_sandbox", async () => {
  await openPanel();
  await waitFor(() => expect(hasLine(NOT_SANDBOX_LINE)).toBe(true));
  const runLine = lineEl(RUN_LINE);
  const sandbox = lineEl(NOT_SANDBOX_LINE);
  expect(runLine).not.toBeNull();
  if (!runLine || !sandbox) return;
  if (runLine === sandbox) {
    const text = sandbox.textContent ?? "";
    expect(text.indexOf(RUN_LINE)).toBeLessThan(text.indexOf(NOT_SANDBOX_LINE));
  } else {
    expect(follows(runLine, sandbox)).toBe(true);
  }
  expect(follows(sandbox, runButton())).toBe(true);
});

const OUTCOMES: [HookRun["outcome"], string][] = [
  ["continues", "Continues"],
  ["context", "Continues; the output is added as context"],
  ["blocks", "Blocks; the agent sees the error output"],
  ["error", "A non-blocking error the agent shows you"],
];

test("run_shows_outcome_and_outputs", async () => {
  const pending = deferred<HookRun | null>();
  api.configHookRun.mockReturnValue(pending.promise);
  await openPanel();
  await sampleField();
  await waitFor(() => expect(runButton()).toBeEnabled());
  fireEvent.click(runButton());
  await waitFor(() => expect(hasLine("Running…")).toBe(true));
  expect(runButton()).toBeDisabled();
  pending.resolve(
    hookRun({
      code: 7,
      outcome: "error",
      stdout: "fake standard output line",
      stderr: "fake standard error line",
      stdoutCut: 1500,
      stderrCut: 2,
      decision: "decision: block\nreason: fake reason",
      stillOpen: true,
    }),
  );
  await waitFor(() => expect(hasLine("A non-blocking error the agent shows you")).toBe(true));
  const shown = shownText();
  expect(shown).toMatch(/\bcode\D{0,6}7\b/i);
  expect(shown).toMatch(/\b4(?:[.,]0+)?\s*(?:s|sec|seconds?)\b|\b4,?000\s*ms\b/);
  expect(shown).toContain("decision: block");
  expect(shown).toContain("reason: fake reason");
  expect(shown).toContain("Output still open; stopped reading");
  expect(shown).toMatch(/\b1,?500\s+bytes not shown/);
  expect(shown).toMatch(/\b2\s+bytes not shown/);
  expect(shown).not.toContain("Stopped at the time limit");
  const codes = codeTexts();
  expect(codes.some((t) => t.includes("fake standard output line"))).toBe(true);
  expect(codes.some((t) => t.includes("fake standard error line"))).toBe(true);
  cleanup();

  for (const [outcome, words] of OUTCOMES) {
    api.configHookRun.mockReset();
    await runWith(hookRun({ outcome, code: outcome === "blocks" ? 2 : 0, stdout: "fake out" }));
    await waitFor(() => expect(hasLine(words)).toBe(true));
    const text = shownText();
    if (outcome === "continues") expect(text).not.toContain("added as context");
    expect(text).not.toMatch(/bytes not shown/);
    expect(text).not.toContain("Output still open; stopped reading");
    cleanup();
  }

  api.configHookRun.mockReset();
  await runWith(hookRun({ code: null, timedOut: true, outcome: "error", ms: 60000 }));
  await waitFor(() => expect(hasLine("Stopped at the time limit")).toBe(true));
});

test("cancelled_run_shows_nothing", async () => {
  await runWith(null);
  await waitFor(() => expect(hasLine("Not run")).toBe(true));
  const text = shownText();
  for (const [, words] of OUTCOMES) expect(text).not.toContain(words);
  expect(text).not.toMatch(/bytes not shown|Stopped at the time limit/);
});

const CANNOT = [
  hookRow({ id: "cfg-9/1111111111111111", level: "managed", editable: false, runnable: false }),
  hookRow({ id: OFF_ID, on: false, runnable: false }),
  hookRow({ id: "cfg-1/2222222222222222", type: "http", command: "", runnable: false }),
];

test("managed_hooks_cannot_run", async () => {
  for (const row of CANNOT) {
    await renderEditor({ kind: "run", hookId: row.id }, overview({ hooks: [...CANNOT] }));
    await waitFor(() =>
      expect(shownText()).toMatch(
        /cannot be test-run|can be test-run|cannot run|read-only|turned off|only command/i,
      ),
    );
    expect(screen.queryByRole("button", { name: /^run$/i })).toBeNull();
    expect(api.configHookRun).not.toHaveBeenCalled();
    cleanup();
  }
});

const RLO = "\u202E";
const NASTY = `fake <script>alert("fake")</script> \u001b[31mred\u001b[0m a${RLO}b`;

test("hook_commands_are_code_text", async () => {
  await openPanel(overview({ hooks: [hookRow({ command: NASTY, matcher: `Ba${RLO}sh` })] }));
  await waitFor(() => expect(codeTexts().some((t) => t.includes("<script>"))).toBe(true));
  expect(document.body.querySelector("script")).toBeNull();
  const codes = codeTexts();
  const command = codes.find((t) => t.includes('<script>alert("fake")</script>'));
  expect(command).toBeDefined();
  expect(command).toContain("[31mred");
  expect(command).toContain("a<U+202E>b");
  expect(codes.some((t) => t.includes("Ba<U+202E>sh"))).toBe(true);
  for (const t of codes) {
    expect(t).not.toContain(RLO);
    expect(t).not.toContain("\u001b");
  }
  expect(shownText()).not.toContain(RLO);
});
