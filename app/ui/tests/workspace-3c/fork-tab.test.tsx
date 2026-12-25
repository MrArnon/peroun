import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { LiveSession } from "../../src/api";
import type { ChatStore } from "../../src/chat/sessionStore";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

type ViewProps = {
  sessionKey: string;
  store: ChatStore;
  onForked?: (session: LiveSession, draft: string) => void;
};

const seen = vi.hoisted(() => new Map<string, unknown>());

const touched = vi.hoisted(() => ({
  touchedFiles: vi.fn(() => ({
    inside: ["/repo/alpha/fake-one.ts", "/repo/alpha/fake-two.ts"],
    outside: ["/elsewhere/fake-three.ts"],
  })),
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/changes/touched", () => touched);
vi.mock("../../src/chat/ChatView", async (importOriginal) => {
  const real = await importOriginal<typeof import("../../src/chat/ChatView")>();
  const { createElement } = await import("react");
  type Props = import("react").ComponentProps<typeof real.ChatView>;
  return {
    ...real,
    ChatView: (props: Props) => {
      seen.set((props as { sessionKey: string }).sessionKey, props);
      return createElement(real.ChatView, props);
    },
  };
});

await import("../../src/api");

const LAYOUT_KEY = "peroun.workspace.layout";

const renderApp = async () => {
  const mod = await import("../../src/App");
  const App = mod.default;
  return render(<App />);
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  seen.clear();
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

const props = (key: string) => seen.get(key) as ViewProps | undefined;

const forked = {
  ...live("s-2", "/repo/alpha", "starting"),
  agentSessionId: "agent-fake-2",
  permissionMode: "plan",
} as unknown as LiveSession;

const seedAndFork = async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["chat:s-1", "chat:s-9"], active: "chat:s-1" },
        { tabs: ["chat:s-8"], active: "chat:s-8" },
      ],
      focus: 1,
    }),
  );
  mocks.agentList.mockResolvedValue([
    { ...live("s-1", "/repo/alpha", "ready"), agentSessionId: "agent-fake-1" },
    live("s-9", "/repo/beta", "ready"),
    live("s-8", "/repo/gamma", "ready"),
  ]);
  await renderApp();
  const pane = await screen.findByRole("region", { name: "Pane 1" });
  await within(pane).findByRole("tab", { name: /alpha/ });
  await within(pane).findByRole("tab", { name: /beta/ });
  await waitFor(() => expect(props("s-1")?.onForked).toBeTypeOf("function"));

  act(() => {
    props("s-1")?.onForked?.(forked, "try again");
  });
  await waitFor(() => expect(props("s-2")).toBeDefined());
  return pane;
};

test("fork_opens_beside_with_the_draft", async () => {
  const pane = await seedAndFork();

  await waitFor(() => expect(within(pane).getAllByRole("tab")).toHaveLength(3));
  const tabs = within(pane).getAllByRole("tab");
  expect(tabs[0]).toHaveTextContent(/alpha/);
  expect(tabs[1]).toHaveTextContent(/alpha/);
  expect(tabs[2]).toHaveTextContent(/beta/);
  expect(tabs[1]).toHaveAttribute("aria-selected", "true");
  expect(tabs[0]).toHaveAttribute("aria-selected", "false");
  const other = screen.getByRole("region", { name: "Pane 2" });
  expect(within(other).getAllByRole("tab")).toHaveLength(1);

  expect(props("s-2")?.store.draft("s-2")).toBe("try again");
  const box = (await within(pane).findByRole("textbox", {
    name: "Message",
  })) as HTMLTextAreaElement;
  await waitFor(() => expect(box.value).toBe("try again"));
  await waitFor(() => expect(box).toHaveFocus());
});

test("fork_records_the_mode", async () => {
  await seedAndFork();
  const store = props("s-2")?.store as ChatStore;
  await waitFor(() =>
    expect((store.get("s-2") as { requestedMode?: unknown }).requestedMode).toBe("plan"),
  );
});
