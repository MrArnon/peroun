import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { ContextBar, contextPercent, NEAR_LIMIT_PERCENT } from "../../src/chat/ContextBar";
import { createChatStore } from "../../src/chat/sessionStore";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const ready = {
  kind: "ready",
  agentSessionId: "s1",
  model: "model-test-2",
  permissionMode: "default",
  cwd: "/tmp/project",
  mcpServers: [],
  slashCommands: [],
};

const usage = (usedTokens: number, windowTokens: number | null) => ({
  kind: "contextUsage",
  usedTokens,
  windowTokens,
});

let seq = 0;
const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string }, ...{ seq } });
  });

const mountChat = (key: string) => {
  render(<ChatView sessionKey={key} title="Chat" cwd="/tmp/project" />);
  push(key, ready);
};

const meter = () => screen.queryByRole("meter", { name: "Context window" });

beforeEach(() => {
  localStorage.clear();
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(() => {
  cleanup();
});

test("bar_hidden_until_window_known", () => {
  mountChat("k-hidden");
  expect(meter()).toBeNull();

  push("k-hidden", usage(4250, null));
  expect(meter()).toBeNull();
  expect(document.querySelector(".context-bar")).toBeNull();

  push("k-hidden", usage(4250, 200000));
  const bar = meter();
  expect(bar).not.toBeNull();
  expect(bar?.closest(".composer")).not.toBeNull();

  push("k-hidden", usage(4250, null));
  expect(meter(), "a model change hides the bar until the next result").toBeNull();
});

test("meter_value_and_tooltip", () => {
  mountChat("k-tooltip");
  push("k-tooltip", usage(84213, 200000));
  const bar = screen.getByRole("meter", { name: "Context window" });
  expect(bar).toHaveClass("context-track");
  expect(bar).toHaveAttribute("aria-valuemin", "0");
  expect(bar).toHaveAttribute("aria-valuemax", "100");
  expect(bar).toHaveAttribute("aria-valuenow", "42");
  expect(bar).toHaveAttribute("aria-valuetext", "42% used, 84,213 of 200,000 tokens");

  const wrapper = bar.closest(".context-bar");
  expect(wrapper).not.toBeNull();
  expect(wrapper).toHaveAttribute("title", "Context window: 84,213 of 200,000 tokens used (42%)");
  expect(wrapper).not.toHaveAttribute("data-near");
  expect(wrapper?.closest(".composer")).not.toBeNull();

  const fill = bar.querySelector<HTMLElement>(".context-fill");
  expect(fill).not.toBeNull();
  expect(fill?.style.width).toBe("42%");

  expect(screen.getByText("Context 42%")).toBeVisible();
  expect(wrapper?.querySelector(".context-label svg")).toBeNull();
});

test("gold_and_visible_percentage_near_the_limit", () => {
  expect(NEAR_LIMIT_PERCENT).toBe(80);
  expect(contextPercent(84213, 200000)).toBe(42);
  expect(contextPercent(170000, 200000)).toBe(85);
  expect(contextPercent(159000, 200000)).toBe(80);
  expect(contextPercent(250000, 200000)).toBe(125);

  const near = render(<ContextBar usedTokens={170000} windowTokens={200000} />);
  const bar = screen.getByRole("meter", { name: "Context window" });
  const wrapper = bar.closest(".context-bar");
  expect(wrapper).toHaveAttribute("data-near");
  expect(wrapper).toHaveAttribute("title", "Context window: 170,000 of 200,000 tokens used (85%)");
  expect(bar).toHaveAttribute("aria-valuenow", "85");
  expect(bar).toHaveAttribute("aria-valuetext", "85% used, 170,000 of 200,000 tokens, nearly full");
  expect(bar.querySelector<HTMLElement>(".context-fill")?.style.width).toBe("85%");
  const text = screen.getByText("Context 85%");
  expect(text).toBeVisible();
  const note = text.closest(".context-label");
  expect(note).not.toBeNull();
  expect(note?.querySelector("svg")).not.toBeNull();
  near.unmount();

  const over = render(<ContextBar usedTokens={250000} windowTokens={200000} />);
  const full = screen.getByRole("meter", { name: "Context window" });
  expect(full).toHaveAttribute("aria-valuenow", "100");
  expect(full).toHaveAttribute(
    "aria-valuetext",
    "125% used, 250,000 of 200,000 tokens, nearly full",
  );
  expect(full.closest(".context-bar")).toHaveAttribute(
    "title",
    "Context window: 250,000 of 200,000 tokens used (125%)",
  );
  expect(full.querySelector<HTMLElement>(".context-fill")?.style.width).toBe("100%");
  expect(screen.getByText("Context 125%")).toBeVisible();
  over.unmount();

  const edge = render(<ContextBar usedTokens={159000} windowTokens={200000} />);
  expect(
    screen.getByRole("meter", { name: "Context window" }).closest(".context-bar"),
  ).toHaveAttribute("data-near");
  expect(screen.getByText("Context 80%")).toBeVisible();
  edge.unmount();

  render(<ContextBar usedTokens={157000} windowTokens={200000} />);
  const below = screen.getByRole("meter", { name: "Context window" });
  expect(below.closest(".context-bar")).not.toHaveAttribute("data-near");
  expect(below).toHaveAttribute("aria-valuetext", "79% used, 157,000 of 200,000 tokens");
  expect(screen.getByText("Context 79%")).toBeVisible();
  expect(below.closest(".context-bar")?.querySelector(".context-label svg")).toBeNull();
});

test("restart_starts_without_old_usage", async () => {
  const store = createChatStore();
  store.dispatch("old", usage(5000, 200000) as never, 1);
  store.carry("old", "new", "Session restarted");
  expect(store.get("new").context ?? null).toBeNull();

  const own = createChatStore();
  own.dispatch("old", usage(5000, 200000) as never, 1);
  own.dispatch("new", usage(700, null) as never, 2);
  own.carry("old", "new", "Session restarted");
  expect(own.get("new").context).toEqual({ usedTokens: 700, windowTokens: null });

  resetEnvironment();
  installMatchMedia(false);
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.agentList.mockResolvedValue([
    { ...live("k1", "/work/alpha", "ready"), agentSessionId: "agent-1" },
  ]);
  mocks.agentStart.mockResolvedValue("k2");
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });

  push("k1", usage(84213, 200000));
  expect(await screen.findByRole("meter", { name: "Context window" })).toBeInTheDocument();

  push("k1", { kind: "closed", reason: "agent process exited" });
  expect(await screen.findByText("Session closed: agent process exited")).toBeInTheDocument();
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  expect(await screen.findByText("Session restarted")).toBeInTheDocument();
  expect(meter()).toBeNull();

  push("k2", { kind: "notice", text: "from the new session" });
  expect(await screen.findByText("from the new session")).toBeInTheDocument();
  expect(meter()).toBeNull();

  push("k2", usage(1000, 200000));
  await waitFor(() =>
    expect(screen.getByRole("meter", { name: "Context window" })).toHaveAttribute(
      "aria-valuetext",
      "1% used, 1,000 of 200,000 tokens",
    ),
  );
});
