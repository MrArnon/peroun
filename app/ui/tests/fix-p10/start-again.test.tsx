import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/AccountSignIn", async () => {
  const { createElement } = await import("react");
  const Fake = (p: { onSignedIn?: () => void }) =>
    createElement("button", { type: "button", onClick: () => p.onSignedIn?.() }, "Fake done");
  return { default: Fake, AccountSignIn: Fake };
});

await import("../../src/api");

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

let seq = 0;
const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

test("a_finished_first_sign_in_starts_a_new_session_and_sends_the_returned_message", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  mocks.agentStart.mockResolvedValue("k2");
  const App = (await import("../../src/App")).default;
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", { kind: "authRequired", methods: [], account: "inherit" });
  push("k1", { kind: "promptsReturned", prompts: [{ text: "first fake message" }] });

  fireEvent.click(await screen.findByRole("button", { name: "Fake done" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  const start = mocks.agentStart.mock.calls[0][0] as Record<string, unknown>;
  expect(start.cwd).toBe("/work/alpha");
  expect("resumeId" in start, "a new session, not the unanswered one resumed").toBe(false);
  await waitFor(() => expect(mocks.agentPrompt).toHaveBeenCalledWith("k2", "first fake message"));
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);
  expect(mocks.agentClose).toHaveBeenCalledWith("k1");
  expect(
    screen.queryByRole("textbox", { name: /message/i }) as HTMLTextAreaElement | null,
  ).not.toHaveValue("first fake message");
});

test("a_new_session_after_sign_in_starts_with_a_clean_transcript", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  mocks.agentStart.mockResolvedValue("k2");
  const App = (await import("../../src/App")).default;
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", { kind: "userMessage", text: "first fake message" });
  push("k1", { kind: "notice", text: "old fake notice" });
  push("k1", { kind: "authRequired", methods: [], account: "inherit" });
  push("k1", { kind: "promptsReturned", prompts: [{ text: "first fake message" }] });
  expect(await screen.findByText("old fake notice")).toBeInTheDocument();

  fireEvent.click(await screen.findByRole("button", { name: "Fake done" }));
  await waitFor(() => expect(mocks.agentPrompt).toHaveBeenCalledWith("k2", "first fake message"));
  expect(await screen.findByText("New session started")).toBeInTheDocument();
  expect(screen.queryByText("old fake notice")).toBeNull();
  expect(screen.queryByText("first fake message")).toBeNull();
  push("k2", { kind: "userMessage", text: "first fake message" });
  expect(screen.getAllByText("first fake message")).toHaveLength(1);
});
