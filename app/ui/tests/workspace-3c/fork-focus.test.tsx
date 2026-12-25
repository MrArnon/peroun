import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { LiveSession } from "../../src/api";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

type ViewProps = { sessionKey: string; onForked?: (session: LiveSession, draft: string) => void };

const seen = vi.hoisted(() => new Map<string, unknown>());
const boxReady = vi.hoisted(() => ({ value: false }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/chat/ChatView", async (importOriginal) => {
  const real = await importOriginal<typeof import("../../src/chat/ChatView")>();
  const { createElement } = await import("react");
  type Props = import("react").ComponentProps<typeof real.ChatView>;
  return {
    ...real,
    ChatView: (props: Props) => {
      seen.set(props.sessionKey, props);
      if (props.sessionKey === "s-2" && !boxReady.value) return createElement("p", null, "Wait");
      return createElement(real.ChatView, props);
    },
  };
});

await import("../../src/api");

beforeEach(() => {
  resetApi();
  localStorage.clear();
  seen.clear();
  boxReady.value = false;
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

test("fork_focus_does_not_wait_for_a_late_message_box", async () => {
  localStorage.setItem(
    "peroun.workspace.layout",
    JSON.stringify({ panes: [{ tabs: ["chat:s-1"], active: "chat:s-1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([live("s-1", "/repo/alpha", "ready")]);
  const App = (await import("../../src/App")).default;
  render(<App />);
  const pane = await screen.findByRole("region", { name: "Pane 1" });
  await waitFor(() => expect((seen.get("s-1") as ViewProps)?.onForked).toBeTypeOf("function"));

  act(() => {
    (seen.get("s-1") as ViewProps).onForked?.(live("s-2", "/repo/alpha", "starting"), "fake");
  });
  await waitFor(() => expect(within(pane).getAllByRole("tab")).toHaveLength(2));

  boxReady.value = true;
  const source = within(pane).getAllByRole("tab")[0];
  source.focus();
  fireEvent.click(source);
  await waitFor(() => expect(source).toHaveAttribute("aria-selected", "true"));
  expect(document.getElementById("panel-chat:s-2")?.querySelector("textarea")).not.toBeNull();
  expect(source).toHaveFocus();
});
