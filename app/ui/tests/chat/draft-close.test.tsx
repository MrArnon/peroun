import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ChatStore } from "../../src/chat/sessionStore";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

const stores = vi.hoisted(() => [] as ChatStore[]);

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/chat/sessionStore", async (importOriginal) => {
  const real = await importOriginal<typeof import("../../src/chat/sessionStore")>();
  return {
    ...real,
    createChatStore: () => {
      const store = real.createChatStore();
      stores.push(store);
      return store;
    },
  };
});

const App = (await import("../../src/App")).default;

beforeEach(() => {
  localStorage.clear();
  resetApi();
  stores.length = 0;
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(cleanup);

const push = (sessionKey: string, event: Record<string, unknown>, seq: number) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string }, ...{ seq } });
  });

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;

test("a_crash_then_restart_keeps_the_draft", async () => {
  mocks.agentList.mockResolvedValue([
    { ...live("k1", "/work/alpha", "ready"), agentSessionId: "agent-1" },
  ]);
  mocks.agentStart.mockResolvedValue("k2");
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  fireEvent.change(box(), { target: { value: "typed before the crash" } });

  push("k1", { kind: "closed", reason: "agent process exited" }, 1);
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  expect(await screen.findByText("Session restarted")).toBeInTheDocument();
  await waitFor(() => expect(box().value).toBe("typed before the crash"));
});

test("closing_the_tab_drops_the_draft", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  mocks.agentClose = vi.fn().mockResolvedValue(undefined);
  render(<App />);
  const tab = await screen.findByRole("tab", { name: /alpha/ });
  fireEvent.change(box(), { target: { value: "never to be sent" } });
  const chats = stores.find((s) => s.draft("k1") === "never to be sent");
  expect(chats).toBeDefined();

  expect(tab).toBeInTheDocument();
  fireEvent.click(screen.getAllByRole("button", { name: /^Close .*alpha/ })[0] as HTMLElement);
  const dialog = await screen.findByRole("alertdialog", { name: "Close session?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Close session" }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: /alpha/ })).toBeNull());
  expect(chats?.draft("k1")).toBe("");
});

test("closing_the_tab_of_a_closed_session_drops_the_draft", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  fireEvent.change(box(), { target: { value: "left behind" } });
  const chats = stores.find((s) => s.draft("k1") === "left behind");
  expect(chats).toBeDefined();

  push("k1", { kind: "closed", reason: "agent process exited" }, 1);
  await screen.findByText("Session closed: agent process exited");
  expect(chats?.draft("k1")).toBe("left behind");
  fireEvent.click(screen.getAllByRole("button", { name: /^Close .*alpha/ })[0] as HTMLElement);
  await waitFor(() => expect(screen.queryByRole("tab", { name: /alpha/ })).toBeNull());
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(chats?.draft("k1")).toBe("");
});
