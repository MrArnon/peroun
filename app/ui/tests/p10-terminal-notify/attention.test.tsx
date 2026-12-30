import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { emitAttention, listening, resetFakes } from "./helpers";

type Notify = (title: string, state: string, visible: boolean, key: unknown) => Promise<void>;

const notify = vi.hoisted(() => ({
  notifyAttention: vi.fn(),
  real: null as Notify | null,
  setNotifyInFront: null as ((on: boolean) => void) | null,
}));

const win = vi.hoisted(() => ({
  windowIsFocused: vi.fn(),
  windowSetBadge: vi.fn(),
  windowSetTheme: vi.fn(),
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/agentsApi", async (original) =>
  (await import("./helpers")).agentsApiMock(original),
);
vi.mock("@tauri-apps/api/event", async () => (await import("./helpers")).eventMock());
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn().mockResolvedValue(undefined),
}));
// Mock functions themselves, so the theme harness keeps this mock.
vi.mock("../../src/ui/windowCalls", () => ({
  windowIsFocused: win.windowIsFocused,
  windowSetBadge: win.windowSetBadge,
  windowSetTheme: win.windowSetTheme,
}));
vi.mock("../../src/notify", async (original) => {
  const real = await original<Record<string, unknown>>();
  notify.real = real.notifyAttention as Notify;
  notify.setNotifyInFront = (await import("../../src/workspace/attention")).setNotifyInFront;
  return {
    ...real,
    notifyAttention: (...a: Parameters<Notify>) => notify.notifyAttention(...a),
  };
});

await import("../../src/api");
await import("../../src/notify");

vi.setConfig({ testTimeout: 30_000 });

const SECRET = "ZEBRA-QUOKKA-4417-synthetic";
const TITLES: Record<string, string> = { "pty-fake-1": "Fake build", "pty-fake-2": "Fake deploy" };

const renderApp = async () => {
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  return render(<App />);
};

const tabOf = (title: string) => screen.getByRole("tab", { name: new RegExp(title) });

const describedAs = (el: HTMLElement) =>
  [
    el.getAttribute("aria-description") ?? "",
    ...(el.getAttribute("aria-describedby") ?? "")
      .split(/\s+/)
      .filter(Boolean)
      .map((id) => document.getElementById(id)?.textContent ?? ""),
    el.textContent ?? "",
    el.getAttribute("title") ?? "",
  ].join(" ");

const MARKS = /Needs you|Finished/;

const footer = () => within(screen.getByRole("contentinfo"));

// Opens both terminals and answers which one is hidden.
const seed = async () => {
  mocks.ptyList.mockResolvedValue([
    { id: "pty-fake-1", sessionId: "", exited: null, title: TITLES["pty-fake-1"] },
    { id: "pty-fake-2", sessionId: "", exited: null, title: TITLES["pty-fake-2"] },
  ]);
  await renderApp();
  await screen.findByRole("tab", { name: /Fake build/ });
  await screen.findByRole("tab", { name: /Fake deploy/ });
  // A restore without a saved layout keeps Start in front, so one terminal is shown first.
  fireEvent.click(tabOf(TITLES["pty-fake-2"]));
  await waitFor(() => expect(tabOf(TITLES["pty-fake-2"])).toHaveAttribute("aria-selected", "true"));
  await waitFor(() => expect(listening()).toBeGreaterThan(0), { timeout: 10_000 });
  const hiddenId = Object.keys(TITLES).find(
    (id) => tabOf(TITLES[id]).getAttribute("aria-selected") !== "true",
  ) as string;
  const shownId = Object.keys(TITLES).find((id) => id !== hiddenId) as string;
  expect(hiddenId).toBeTruthy();
  expect(tabOf(TITLES[shownId])).toHaveAttribute("aria-selected", "true");
  for (const id of Object.keys(TITLES)) expect(describedAs(tabOf(TITLES[id]))).not.toMatch(MARKS);
  return { hiddenId, shownId };
};

const callsWith = (state: string) =>
  notify.notifyAttention.mock.calls.filter((c) => c[1] === state) as Parameters<Notify>[];

const opensNoTab = (key: unknown) =>
  typeof key !== "string" || !Object.keys(TITLES).some((id) => key.includes(id));

const settle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 100));
  });

beforeEach(() => {
  resetApi();
  resetFakes();
  localStorage.clear();
  notify.notifyAttention.mockReset().mockResolvedValue(undefined);
  win.windowIsFocused.mockReset().mockResolvedValue(false);
  win.windowSetBadge.mockReset().mockResolvedValue(undefined);
  win.windowSetTheme.mockReset().mockResolvedValue(undefined);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  installMatchMedia(false);
});

afterEach(() => {
  notify.setNotifyInFront?.(false);
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("a_waiting_call_marks_the_tab_and_notifies", async () => {
  // The real rule runs behind the spy, so its in-window notice offers Show.
  win.windowIsFocused.mockResolvedValue(true);
  notify.setNotifyInFront?.(true);
  notify.notifyAttention.mockImplementation((...a: Parameters<Notify>) =>
    notify.real ? notify.real(...a) : Promise.resolve(),
  );
  const { hiddenId, shownId } = await seed();
  const title = TITLES[hiddenId];

  await emitAttention({ tab: hiddenId, kind: "waiting" });
  await waitFor(() => expect(describedAs(tabOf(title))).toMatch(/Needs you/));
  expect(describedAs(tabOf(TITLES[shownId]))).not.toMatch(MARKS);
  expect(await footer().findByRole("button", { name: "1 need you" })).toBeInTheDocument();

  await waitFor(() => expect(callsWith("needsYou")).toHaveLength(1));
  const [text, , visible, key] = callsWith("needsYou")[0];
  expect(text).toMatch(new RegExp(`^Terminal: \`?${title}\`? needs you$`));
  expect(visible).toBe(false);
  expect(typeof key).toBe("string");
  expect(key as string).toContain(hiddenId);

  const show = await screen.findByRole("button", { name: /^Show\b/ });
  fireEvent.click(show);
  await waitFor(() => expect(tabOf(title)).toHaveAttribute("aria-selected", "true"));
  await waitFor(() => expect(describedAs(tabOf(title))).not.toMatch(MARKS));

  notify.notifyAttention.mockClear();
  await emitAttention({ tab: null, kind: "waiting" });
  await waitFor(() => expect(callsWith("needsYou")).toHaveLength(1));
  const [other, , , otherKey] = callsWith("needsYou")[0];
  expect(other).toBe("An agent in another terminal needs you");
  expect(opensNoTab(otherKey)).toBe(true);
  await settle();
  for (const id of Object.keys(TITLES)) expect(describedAs(tabOf(TITLES[id]))).not.toMatch(MARKS);
  for (const b of screen.queryAllByRole("button", { name: /^Show\b/ })) fireEvent.click(b);
  await settle();
  expect(tabOf(title)).toHaveAttribute("aria-selected", "true");
  expect(tabOf(TITLES[shownId])).toHaveAttribute("aria-selected", "false");
});

test("finished_marks_and_clears_when_shown", async () => {
  const { hiddenId, shownId } = await seed();
  const title = TITLES[hiddenId];

  await emitAttention({ tab: hiddenId, kind: "finished" });
  await waitFor(() => expect(describedAs(tabOf(title))).toMatch(/Finished/));
  expect(describedAs(tabOf(title))).not.toMatch(/Needs you/);
  await waitFor(() => expect(callsWith("finished")).toHaveLength(1));
  const [text, , visible, key] = callsWith("finished")[0];
  expect(text).toMatch(new RegExp(`^Terminal: \`?${title}\`? finished$`));
  expect(visible).toBe(false);
  expect(key as string).toContain(hiddenId);
  expect(callsWith("needsYou")).toHaveLength(0);

  fireEvent.click(tabOf(title));
  await waitFor(() => expect(tabOf(title)).toHaveAttribute("aria-selected", "true"));
  await waitFor(() => expect(describedAs(tabOf(title))).not.toMatch(MARKS));
  expect(tabOf(TITLES[shownId])).toHaveAttribute("aria-selected", "false");

  notify.notifyAttention.mockClear();
  await emitAttention({ tab: hiddenId, kind: "finished" });
  await waitFor(() => expect(callsWith("finished")).toHaveLength(1));
  expect(callsWith("finished")[0][2]).toBe(true);

  notify.notifyAttention.mockClear();
  await emitAttention({ tab: null, kind: "finished" });
  await waitFor(() => expect(callsWith("finished")).toHaveLength(1));
  const [other, , , otherKey] = callsWith("finished")[0];
  expect(other).toBe("An agent in another terminal finished");
  expect(opensNoTab(otherKey)).toBe(true);
  await settle();
  expect(describedAs(tabOf(TITLES[shownId]))).not.toMatch(MARKS);
});

test("notices_carry_no_agent_text", async () => {
  const { hiddenId } = await seed();
  const title = TITLES[hiddenId];
  const extra = {
    text: `the agent said ${SECRET}`,
    message: `waiting on ${SECRET}`,
    title: `Fake title ${SECRET}`,
    cwd: `/fake/${SECRET}`,
    last_assistant_message: SECRET,
  };

  await emitAttention({ tab: hiddenId, kind: "waiting", ...extra });
  await emitAttention({ tab: hiddenId, kind: "finished", ...extra });
  await emitAttention({ tab: null, kind: "waiting", ...extra });
  await waitFor(() => expect(notify.notifyAttention.mock.calls.length).toBeGreaterThanOrEqual(3));
  await settle();

  for (const call of notify.notifyAttention.mock.calls) {
    expect(JSON.stringify(call)).not.toContain(SECRET);
  }
  const texts = notify.notifyAttention.mock.calls.map((c) => String(c[0]));
  for (const t of texts.filter((x) => x.startsWith("Terminal:"))) {
    const rest = t
      .replace("Terminal:", "")
      .replace(title, "")
      .replace(/needs you|finished/, "");
    expect(rest, t).toMatch(/^[\s`]*$/);
  }
  expect(texts).toContain("An agent in another terminal needs you");
  expect(document.body.textContent ?? "").not.toContain(SECRET);
  for (const el of Array.from(document.body.querySelectorAll("*"))) {
    for (const attr of Array.from(el.attributes)) expect(attr.value).not.toContain(SECRET);
  }
});
