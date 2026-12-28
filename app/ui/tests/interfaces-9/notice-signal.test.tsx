import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { NOTICES_MAX } from "../../src/releaseLimits";
import type { NoticeAsk, ShownAsk } from "../../src/workspace/toast/signal";
import { installMatchMedia } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

type SlotProps = { asks: ShownAsk[]; onShow: (sessionKey: string) => void };

const slot = vi.hoisted(() => ({ loads: 0, props: [] as unknown[] }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("../../src/workspace/toast/NoticeSlot", () => {
  slot.loads++;
  const NoticeSlot = (p: SlotProps) => {
    slot.props.push(p);
    return null;
  };
  return { default: NoticeSlot };
});

const LAYOUT_KEY = "peroun.workspace.layout";

const ask = (n: number, sessionKey = "k2"): NoticeAsk => ({
  sessionKey,
  title: `Fake ask ${n}`,
  state: "needsYou",
});

beforeEach(() => {
  localStorage.clear();
  installMatchMedia(false);
  slot.props.length = 0;
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("notice_signal_reaches_its_listener", async () => {
  expect(NOTICES_MAX).toBe(3);
  vi.resetModules();
  const signal = await import("../../src/workspace/toast/signal");
  const heard: NoticeAsk[] = [];
  for (let n = 1; n <= NOTICES_MAX + 2; n++) signal.raiseNotice(ask(n));
  const off = signal.onNoticeAsked((n) => heard.push(n));
  expect(typeof off).toBe("function");
  expect(
    heard.map((n) => n.title),
    "the oldest asks are dropped first",
  ).toEqual(["Fake ask 3", "Fake ask 4", "Fake ask 5"]);
  signal.raiseNotice(ask(6));
  expect(heard.map((n) => n.title).at(-1)).toBe("Fake ask 6");
  expect(heard[0]).toEqual(ask(3));

  off();
  signal.raiseNotice(ask(7));
  expect(heard).toHaveLength(4);
  const later: NoticeAsk[] = [];
  signal.onNoticeAsked((n) => later.push(n));
  expect(
    later.map((n) => n.title),
    "an ask with no listener waits for the next",
  ).toEqual(["Fake ask 7"]);

  const replaced: NoticeAsk[] = [];
  signal.onNoticeAsked((n) => replaced.push(n));
  signal.raiseNotice(ask(8));
  expect(
    replaced.map((n) => n.title),
    "one listener at a time",
  ).toEqual(["Fake ask 8"]);
  expect(later).toHaveLength(1);
});

test("notice_signal_reaches_its_listener through the workspace", async () => {
  vi.resetModules();
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  const signal = await import("../../src/workspace/toast/signal");
  slot.loads = 0;
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  const beta = await screen.findByRole("tab", { name: /beta/ });
  await act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });
  expect(slot.loads, "the slot loads only on the first ask").toBe(0);

  for (let n = 1; n <= NOTICES_MAX + 1; n++) {
    await act(async () => {
      signal.raiseNotice(ask(n));
    });
  }
  await waitFor(() => {
    const last = slot.props.at(-1) as SlotProps | undefined;
    expect(last?.asks.map((a) => a.title)).toEqual(["Fake ask 2", "Fake ask 3", "Fake ask 4"]);
  });
  expect(slot.loads).toBe(1);
  const last = slot.props.at(-1) as SlotProps;
  const seqs = last.asks.map((a) => a.seq);
  for (let i = 1; i < seqs.length; i++) {
    expect(seqs[i] as number, `seq rises: ${seqs}`).toBeGreaterThan(seqs[i - 1] as number);
  }
  expect(last.asks[0]).toMatchObject({ ...ask(2), seq: seqs[0] });

  await act(async () => {
    signal.raiseNotice(ask(5));
  });
  await waitFor(() => {
    const now = slot.props.at(-1) as SlotProps;
    expect(now.asks.map((a) => a.title)).toEqual(["Fake ask 3", "Fake ask 4", "Fake ask 5"]);
    expect(now.asks[2]?.seq as number).toBeGreaterThan(seqs[2] as number);
  });

  expect(beta).toHaveAttribute("aria-selected", "false");
  await act(async () => {
    (slot.props.at(-1) as SlotProps).onShow("k2");
  });
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: /beta/ })).toHaveAttribute("aria-selected", "true"),
  );
});
