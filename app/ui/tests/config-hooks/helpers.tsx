import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import { HOOK_EVENTS } from "../../src/config/limits";
import type {
  ConfigOverview,
  HookRequest,
  HookRow,
  HookRun,
  Level,
  LevelInfo,
  Preview,
} from "../../src/config/types";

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
  configSampleSessions: vi.fn(),
  configSessionSample: vi.fn(),
};

export const configApiMock = () => ({ ...api });

type DiffProps = {
  preview: Preview;
  busy: boolean;
  outcome: string | null;
  onSave(): void;
  onCancel(): void;
};

const FakeDiffSlot = (p: DiffProps) => (
  <div role="dialog" aria-label="Fake review">
    <p>Fake review of {p.preview.label}</p>
    {p.outcome ? <p>{p.outcome}</p> : null}
    <button type="button" onClick={() => p.onCancel()}>
      Fake cancel
    </button>
    <button type="button" disabled={p.busy} onClick={() => p.onSave()}>
      Fake save
    </button>
  </div>
);

export const diffSlotMock = () => ({ ConfigDiffSlot: FakeDiffSlot, default: FakeDiffSlot });

export const FOLDER = "/tmp/fake-project";
export const TEXT_MANAGED = "Managed settings are read-only";
export const HOOK_ID = "cfg-1/0123456789abcdef";
export const OFF_ID = "cfg-1/off-fedcba9876543210";
export const SAMPLE = JSON.stringify(
  {
    session_id: "00000000-0000-4000-8000-000000000000",
    transcript_path: "<scratch>/transcript.jsonl",
    cwd: "<scratch>",
    hook_event_name: "PreToolUse",
    tool_name: "Bash",
    tool_input: { command: "echo sample" },
  },
  null,
  2,
);

const levelInfo = (level: Level, readOnly: string | null = null): LevelInfo => ({
  level,
  root: `/fake/${level}`,
  readOnly,
  items: [],
  truncated: 0,
  unreadable: 0,
});

const SETTINGS_IDS: Record<string, string> = { local: "cfg-3", project: "cfg-2", user: "cfg-1" };

export function hookRow(over: Partial<HookRow> = {}): HookRow {
  return {
    id: HOOK_ID,
    level: "user",
    event: "PreToolUse",
    matcher: "Bash",
    type: "command",
    command: "echo fake-hook",
    commandHidden: false,
    timeout: 30,
    on: true,
    editable: true,
    runnable: true,
    ...over,
  };
}

export function overview(over: Partial<ConfigOverview> = {}): ConfigOverview {
  return {
    folder: FOLDER,
    levels: [
      levelInfo("managed", TEXT_MANAGED),
      levelInfo("local"),
      levelInfo("project"),
      levelInfo("user"),
    ],
    settings: (["local", "project", "user"] as const).map((level) => ({
      level,
      itemId: SETTINGS_IDS[level],
      baseHash: `fake-hash-${level}`,
      rows: [],
      problem: null,
      secret: false,
    })),
    effective: [],
    hooks: [hookRow()],
    allHooksOff: [],
    provenance: null,
    status: null,
    commandLine: null,
    ...over,
  };
}

export function preview(label = "settings.json", previewId = "fake-preview-1"): Preview {
  return {
    previewId,
    label,
    path: `/fake/user/${label}`,
    diff: { hunks: [] } as unknown as Preview["diff"],
    problems: [],
    warnings: [],
    commands: [],
    reach: { sessions: 0, restart: 0, categories: [] },
  };
}

export function hookRun(over: Partial<HookRun> = {}): HookRun {
  return {
    code: 0,
    timedOut: false,
    ms: 4000,
    stdout: "",
    stderr: "",
    stdoutCut: 0,
    stderrCut: 0,
    outcome: "continues",
    decision: null,
    stillOpen: false,
    ...over,
  };
}

export function resetApi() {
  for (const fn of Object.values(api)) {
    fn.mockReset();
    fn.mockRejectedValue(new Error("fake: not expected in this test"));
  }
  api.configPreview.mockResolvedValue(preview());
  api.configSave.mockResolvedValue({ kind: "saved", itemId: "cfg-1" });
  api.configHookEdit.mockResolvedValue(preview());
  api.configHookRemove.mockResolvedValue(preview());
  api.configHookSetOn.mockResolvedValue(preview());
  api.configHookSample.mockResolvedValue(SAMPLE);
  api.configHookRun.mockResolvedValue(hookRun());
}

export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

export async function renderEditor(request: HookRequest, ov: ConfigOverview = overview()) {
  const { HookEditorSlot } = await import("../../src/config/HookEditorSlot");
  const onDone = vi.fn();
  render(<HookEditorSlot request={request} overview={ov} onDone={onDone} />);
  await waitFor(() => expect(screen.queryByText("Loading…")).toBeNull());
  return { onDone };
}

// Some flows may ask before they call the core; others call it as they open.
export async function startIfAsked(called: () => boolean, name: RegExp) {
  if (!called()) {
    const button = screen
      .queryAllByRole("button", { name })
      .find((b) => !(b as HTMLButtonElement).disabled);
    if (button) fireEvent.click(button);
  }
  await waitFor(() => expect(called()).toBe(true));
}

export const reviewDialog = () => screen.findByRole("dialog", { name: "Fake review" });

export async function saveReview(previewId = "fake-preview-1") {
  fireEvent.click(within(await reviewDialog()).getByRole("button", { name: "Fake save" }));
  await waitFor(() => expect(api.configSave).toHaveBeenCalledWith(previewId));
}

export const typeIn = (el: HTMLElement, value: string) =>
  fireEvent.change(el, { target: { value } });

export const reviewButton = () => screen.getByRole("button", { name: /^review/i });

const matches = (text: string, want: string | RegExp) =>
  typeof want === "string" ? text === want : want.test(text);

export function choose(field: HTMLElement, want: string | RegExp) {
  const options = Array.from((field as HTMLSelectElement).options ?? []);
  const option = options.find(
    (o) => matches(o.value, want) || matches((o.textContent ?? "").trim(), want),
  );
  if (!option) throw new Error(`no option ${String(want)}`);
  fireEvent.change(field, { target: { value: option.value } });
}

export function pickLevel(want: RegExp) {
  const select = screen.queryByRole("combobox", { name: /level/i });
  if (select) choose(select, want);
  else fireEvent.click(screen.getByRole("radio", { name: want }));
}

// The innermost element whose text holds `s`.
export function lineEl(s: string): Element | null {
  const all = Array.from(document.body.querySelectorAll("*"));
  return (
    all.find(
      (el) =>
        (el.textContent ?? "").includes(s) &&
        !Array.from(el.children).some((c) => (c.textContent ?? "").includes(s)),
    ) ?? null
  );
}

export const hasLine = (s: string) => lineEl(s) !== null;

export const shownText = (): string => {
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const out: string[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    if (n.parentElement?.closest("textarea, input, select, option")) continue;
    out.push(n.textContent ?? "");
  }
  return out.join(" ");
};

export const codeTexts = (): string[] =>
  Array.from(document.body.querySelectorAll("code, pre")).map((c) => c.textContent ?? "");

export const follows = (a: Node, b: Node): boolean =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

type EventEntry = { name: string; suggestions: string[] };

const stringsIn = (values: unknown[]): string[] =>
  values.flatMap((v) =>
    typeof v === "string" ? [v] : Array.isArray(v) ? v.filter((x) => typeof x === "string") : [],
  );

// Reads the events list whatever its exact shape: names, pairs, records or objects.
export function hookEvents(): EventEntry[] {
  const raw = HOOK_EVENTS as unknown;
  const list: unknown[] = Array.isArray(raw) ? raw : Object.entries(raw as Record<string, unknown>);
  return list.map((item) => {
    if (typeof item === "string") return { name: item, suggestions: [] };
    if (Array.isArray(item))
      return { name: String(item[0]), suggestions: stringsIn(item.slice(1)) };
    const o = item as Record<string, unknown>;
    const name = [o.name, o.event, ...Object.values(o)].find((v) => typeof v === "string");
    const lists = Object.values(o).filter((v) => Array.isArray(v));
    return { name: String(name), suggestions: stringsIn(lists) };
  });
}

export const suggestionsFor = (event: string): string[] =>
  hookEvents().find((e) => e.name === event)?.suggestions ?? [];

// Every value a list in the page offers (datalist options or listbox options).
export const offeredValues = (): string[] =>
  Array.from(document.body.querySelectorAll("option, [role=option]")).flatMap((o) => [
    (o as HTMLOptionElement).value ?? "",
    (o.textContent ?? "").trim(),
  ]);

// A field that cannot change: no field at all, or one disabled or read-only.
export function expectFixed(label: RegExp, value: RegExp) {
  const field = screen.queryByLabelText(label);
  if (field instanceof HTMLSelectElement) {
    expect(field.disabled || field.getAttribute("aria-readonly") === "true").toBe(true);
    const shown = field.selectedOptions[0];
    expect(matches(shown?.value ?? "", value) || matches(shown?.textContent ?? "", value)).toBe(
      true,
    );
  } else if (field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement) {
    expect(field.disabled || field.readOnly || field.getAttribute("aria-readonly") === "true").toBe(
      true,
    );
    expect(field.value).toMatch(value);
  } else {
    expect(shownText()).toMatch(value);
  }
}
