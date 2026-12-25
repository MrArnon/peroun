import "@testing-library/jest-dom/vitest";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import type { ComponentProps, ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { Composer } from "../../src/chat/Composer";
import { Icon } from "../../src/ui/icons";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

type Props = ComponentProps<typeof Composer>;

const composerProps = (mode: string | null) =>
  ({
    sessionKey: "s-fake",
    running: false,
    onSend: vi.fn(() => undefined),
    onInterrupt: vi.fn(),
    onSetMode: vi.fn(),
    mode,
  }) as unknown as Props;

const composerRoot = () => {
  const root = screen.getByRole("textbox", { name: "Message" }).closest(".composer");
  if (!root) throw new Error("no .composer around the message box");
  return root;
};

let seq = 0;
const push = (event: Record<string, unknown>, sessionKey = "k1") =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const ready = (permissionMode: string) => ({
  kind: "ready",
  agentSessionId: "s1",
  model: "m-fake-1",
  permissionMode,
  cwd: "/tmp/project",
  mcpServers: [],
  slashCommands: [],
});

const mountChat = () =>
  render(<ChatView sessionKey="k1" title="My chat" profileName="Work" cwd="/tmp/project" />);

const pill = () => screen.getByRole("button", { name: /^Mode: / });

const signature = (svg: Element) => svg.innerHTML.replace(/\s+/g, " ").trim();

const iconSignature = (name: "dot" | "check") => {
  const { container, unmount } = render(<Icon name={name} />);
  const svg = container.querySelector("svg");
  const sig = svg ? signature(svg) : "";
  unmount();
  return sig;
};

const textNode = (root: Element, label: string) => {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) nodes.push(n as Text);
  return (
    nodes.find((n) => n.data.trim() === label) ?? nodes.find((n) => n.data.includes(label)) ?? null
  );
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.agentSetModel = vi.fn().mockResolvedValue(undefined);
  mocks.agentSetEffort = vi.fn().mockResolvedValue(undefined);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("composer_carries_the_reported_mode", () => {
  const { rerender } = render(<Composer {...composerProps("plan")} />);
  expect(composerRoot()).toHaveAttribute("data-mode", "plan");

  for (const mode of ["auto", "acceptEdits", "default", "dontAsk", "bypassPermissions"]) {
    rerender(<Composer {...composerProps(mode)} />);
    expect(composerRoot()).toHaveAttribute("data-mode", mode);
  }

  rerender(<Composer {...composerProps(null)} />);
  expect(composerRoot()).not.toHaveAttribute("data-mode");
  cleanup();

  const { mode: _mode, ...noMode } = composerProps(null) as unknown as Record<string, unknown>;
  render(<Composer {...(noMode as unknown as Props)} />);
  expect(composerRoot()).not.toHaveAttribute("data-mode");
});

test("pill_icon_per_mode", () => {
  const dot = iconSignature("dot");
  const check = iconSignature("check");
  const svgsOf = (el: Element) => Array.from(el.querySelectorAll("svg"));

  mountChat();
  const seen: Record<string, { el: HTMLElement; svgs: SVGElement[] }> = {};
  const record = (mode: string, name: string) => {
    const el = screen.getByRole("button", { name });
    expect(el).toHaveAccessibleName(name);
    seen[mode] = { el: el.cloneNode(true) as HTMLElement, svgs: [] };
    seen[mode].svgs = svgsOf(seen[mode].el);
  };

  push(ready("acceptEdits"));
  record("acceptEdits", "Mode: Accept edits");
  for (const [mode, name] of [
    ["plan", "Mode: Plan"],
    ["auto", "Mode: Auto"],
    ["default", "Mode: Manual"],
    ["dontAsk", "Mode: Don't ask"],
  ] as const) {
    push({ kind: "modeChanged", mode });
    record(mode, name);
  }
  expect(screen.getAllByRole("button", { name: /^Mode: / })).toHaveLength(1);
  cleanup();

  mountChat();
  push(ready("bypassPermissions"));
  const bypass = pill();
  seen.bypassPermissions = { el: bypass.cloneNode(true) as HTMLElement, svgs: svgsOf(bypass) };

  const baseline = new Set(seen.default.svgs.map((s) => s.outerHTML));
  expect(
    seen.dontAsk.svgs.map((s) => s.outerHTML),
    "Don't ask has no mode icon",
  ).toEqual(seen.default.svgs.map((s) => s.outerHTML));
  const modeIcon = (mode: string) => {
    const extra = seen[mode].svgs.filter((s) => !baseline.has(s.outerHTML));
    expect(extra, `${mode} shows one mode icon`).toHaveLength(1);
    return extra[0];
  };
  const isCircle = (svg: Element) =>
    signature(svg) === dot ||
    (signature(svg) !== check && svg.querySelector("circle, ellipse") !== null);

  for (const [mode, label] of [
    ["plan", "Plan"],
    ["auto", "Auto"],
    ["acceptEdits", "Accept edits"],
  ] as const) {
    const icon = modeIcon(mode);
    const text = textNode(seen[mode].el, label);
    expect(text, `${mode} label text`).not.toBeNull();
    expect(
      icon.compareDocumentPosition(text as Text) & Node.DOCUMENT_POSITION_FOLLOWING,
      `${mode} icon comes before the label`,
    ).toBeTruthy();
  }
  for (const mode of ["plan", "auto", "bypassPermissions"]) {
    expect(isCircle(modeIcon(mode)), `${mode} shows the circle`).toBe(true);
  }
  const tick = modeIcon("acceptEdits");
  expect(isCircle(tick), "Accept edits shows no circle").toBe(false);
  expect(
    signature(tick) === check || tick.querySelector("path, polyline") !== null,
    "Accept edits shows the check",
  ).toBe(true);
});

test("nothing_else_is_marked", async () => {
  localStorage.setItem(
    "peroun.workspace.layout",
    JSON.stringify({ panes: [{ tabs: ["chat:k1"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  const liveList = await screen.findByRole("region", { name: "Live sessions" });
  push(ready("auto"));
  await screen.findByRole("button", { name: "Mode: Auto" });

  const marked = Array.from(document.querySelectorAll("[data-mode]"));
  expect(
    marked.some((el) => el.matches(".composer") && el.getAttribute("data-mode") === "auto"),
  ).toBe(true);
  for (const el of marked) {
    expect(
      el.closest(".composer"),
      `${el.tagName}.${el.className} carries data-mode`,
    ).not.toBeNull();
  }

  const unmarked = (el: Element, what: string) => {
    expect(el.hasAttribute("data-mode"), what).toBe(false);
    expect(el.querySelector("[data-mode]"), `inside ${what}`).toBeNull();
  };
  for (const tab of screen.getAllByRole("tab")) unmarked(tab, `tab ${tab.textContent}`);
  unmarked(liveList, "Live sessions");
  for (const row of within(liveList).queryAllByRole("listitem")) unmarked(row, "Live row");
  unmarked(screen.getByRole("contentinfo"), "status bar");
  for (const status of screen.queryAllByRole("status")) {
    expect(status.hasAttribute("data-mode"), "status element").toBe(false);
  }
  for (const nav of screen.queryAllByRole("navigation")) unmarked(nav, "navigation");
});
