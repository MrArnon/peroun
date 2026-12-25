import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { Composer } from "../../src/chat/Composer";
import { nextMode } from "../../src/chat/modeCycle";

vi.mock("../../src/api");

type Props = ComponentProps<typeof Composer>;

type Extra = {
  mode?: string | null;
  disabled?: boolean;
  slashCommands?: string[];
  cwd?: string;
  withSetMode?: boolean;
};

function mount(extra: Extra = {}) {
  const onSetMode = vi.fn();
  const props: Record<string, unknown> = {
    sessionKey: "s-fake",
    running: false,
    onSend: vi.fn(() => undefined),
    onInterrupt: vi.fn(),
  };
  if ("mode" in extra) props.mode = extra.mode;
  if (extra.disabled !== undefined) props.disabled = extra.disabled;
  if (extra.slashCommands) props.slashCommands = extra.slashCommands;
  if (extra.cwd) props.cwd = extra.cwd;
  if (extra.withSetMode !== false) props.onSetMode = onSetMode;
  render(<Composer {...(props as unknown as Props)} />);
  const box = screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  return { box, onSetMode };
}

const shiftTab = (el: HTMLElement, more: Record<string, unknown> = {}) =>
  fireEvent.keyDown(el, { key: "Tab", code: "Tab", shiftKey: true, ...more });

const politeRegions = () =>
  Array.from(
    document.querySelectorAll<HTMLElement>('[aria-live="polite"], [role="status"]'),
  ).filter((el) => el.getAttribute("aria-live") !== "off");

const regionSaying = (text: string) =>
  politeRegions().find((el) => (el.textContent ?? "").trim() === text);

beforeEach(() => {
  localStorage.clear();
  vi.mocked(api.workspaceFiles).mockReset();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  localStorage.clear();
});

test("next_mode_order", () => {
  const from = ["auto", "plan", "acceptEdits", "default", "dontAsk", "bypassPermissions", null];
  expect(from.map((m) => nextMode(m))).toEqual([
    "plan",
    "acceptEdits",
    "default",
    "auto",
    "auto",
    "auto",
    "auto",
  ]);
});

test("shift_tab_sets_the_next_mode", () => {
  const { box, onSetMode } = mount({ mode: "plan" });
  box.focus();
  const notPrevented = shiftTab(box);
  expect(onSetMode).toHaveBeenCalledTimes(1);
  expect(onSetMode).toHaveBeenCalledWith("acceptEdits");
  expect(notPrevented).toBe(false);
  expect(document.activeElement).toBe(box);
  expect(regionSaying("Mode: Accept edits")).toBeDefined();
});

test("other_keys_and_modifiers_do_nothing", () => {
  const { box, onSetMode } = mount({ mode: "plan" });
  box.focus();
  fireEvent.keyDown(box, { key: "Tab", code: "Tab" });
  shiftTab(box, { ctrlKey: true });
  shiftTab(box, { altKey: true });
  fireEvent.compositionStart(box);
  shiftTab(box, { isComposing: true, keyCode: 229 });
  fireEvent.compositionEnd(box);
  expect(onSetMode).not.toHaveBeenCalled();
  expect(regionSaying("Mode: Accept edits")).toBeUndefined();
});

test("lists_open_keep_shift_tab", async () => {
  const slash = mount({ mode: "plan", slashCommands: ["compact", "review"] });
  fireEvent.change(slash.box, { target: { value: "/" } });
  expect(screen.getByRole("listbox", { name: "Slash commands" })).toBeInTheDocument();
  shiftTab(slash.box);
  expect(slash.onSetMode).not.toHaveBeenCalled();
  cleanup();

  vi.useFakeTimers();
  vi.mocked(api.workspaceFiles).mockResolvedValue({
    files: [
      { path: "alpha-fake.ts", kind: "file" },
      { path: "alpha-dir", kind: "folder" },
    ],
    truncated: false,
    repo: true,
  });
  const mention = mount({ mode: "plan", cwd: "/fake/work" });
  fireEvent.change(mention.box, { target: { value: "@al" } });
  await act(async () => {
    await vi.advanceTimersByTimeAsync(60);
  });
  await act(async () => {
    await Promise.resolve();
  });
  expect(screen.getByRole("listbox", { name: "Files and folders" })).toBeInTheDocument();
  shiftTab(mention.box);
  expect(mention.onSetMode).not.toHaveBeenCalled();
});

test("no_mode_or_disabled_does_nothing", () => {
  const cases: Extra[] = [
    { mode: null },
    {},
    { mode: "plan", disabled: true },
    { mode: "plan", withSetMode: false },
  ];
  for (const c of cases) {
    const { box, onSetMode } = mount(c);
    const notPrevented = shiftTab(box);
    expect(onSetMode).not.toHaveBeenCalled();
    expect(notPrevented).toBe(true);
    cleanup();
  }
});

test("live_region_mounted_empty", () => {
  const { box } = mount({ mode: "auto" });
  const before = new Map(politeRegions().map((el) => [el, el.textContent ?? ""]));
  expect([...before.values()]).toContain("");
  shiftTab(box);
  const region = regionSaying("Mode: Plan");
  expect(region).toBeDefined();
  expect(before.has(region as HTMLElement)).toBe(true);
  expect(before.get(region as HTMLElement)).toBe("");
});
