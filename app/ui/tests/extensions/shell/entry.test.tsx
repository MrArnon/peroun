import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Icon } from "../../../src/ui/icons";
import { mcpProblems } from "../../../src/workspace/mcpProblems";
import { installMatchMedia, tauri } from "../../theme/harness";
import { listeners, live, mocks, resetApi } from "../../workspace/helpers";
import { resetExtApi } from "./helpers";

type LiveRow = {
  name: string;
  status: string;
  source: string | null;
  scope: string | null;
  error: string | null;
  toolCount: number;
  serverVersion: string | null;
};

type FakeViewProps = {
  onOpenTerminal: (ptyId: string, title: string) => void;
  onLiveStatus: (sessionKey: string, servers: LiveRow[]) => void;
};

const view = vi.hoisted(() => ({ props: null as FakeViewProps | null }));

vi.mock("@xterm/xterm", async () => (await import("../../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../../workspace/helpers")).fitMock());
vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());
vi.mock("../../../src/extensions/ExtensionsView", async () => {
  const { createElement } = await import("react");
  return {
    default: (props: FakeViewProps) => {
      view.props = props;
      return createElement("p", null, "Manager loaded");
    },
  };
});

const LAYOUT_KEY = "peroun.workspace.layout";
const BRANDS = /claude|anthropic/i;

const renderApp = async () => {
  const mod = (await import("../../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

beforeEach(() => {
  resetApi();
  resetExtApi();
  view.props = null;
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));
const managerButton = (name: string | RegExp = /^Plugins and MCP/) =>
  activity().getByRole("button", { name });

const openManager = async () => {
  fireEvent.click(managerButton());
  await within(screen.getByRole("complementary", { name: "Plugins and MCP" })).findByText(
    "Manager loaded",
  );
  await waitFor(() => expect(view.props).not.toBeNull());
  return view.props as FakeViewProps;
};

const row = (name: string, status: string): LiveRow => ({
  name,
  status,
  source: null,
  scope: null,
  error: null,
  toolCount: 0,
  serverVersion: null,
});

const ready = (sessionKey: string, cwd: string, mcpServers: { name: string; status: string }[]) =>
  act(() => {
    listeners.agentEvent?.({
      sessionKey,
      event: {
        kind: "ready",
        agentSessionId: `agent-${sessionKey}`,
        model: "m",
        permissionMode: "default",
        cwd,
        mcpServers,
        slashCommands: [],
      },
    });
  });

test("activity_item_named_and_toggles_view", async () => {
  await renderApp();
  const buttons = activity().getAllByRole("button");
  const sessions = managerButton("Sessions");
  const manager = managerButton();
  const settings = managerButton("Settings");
  const at = (b: HTMLElement) => buttons.indexOf(b);
  expect(at(sessions)).toBeGreaterThanOrEqual(0);
  expect(at(manager)).toBeGreaterThan(at(sessions));
  expect(at(settings)).toBeGreaterThan(at(manager));
  expect(manager).toHaveAttribute("aria-pressed", "false");
  expect(manager.querySelector("svg")).not.toBeNull();

  fireEvent.click(manager);
  const sidebar = screen.getByRole("complementary", { name: "Plugins and MCP" });
  expect(await within(sidebar).findByText("Manager loaded")).toBeInTheDocument();
  expect(manager).toHaveAttribute("aria-pressed", "true");
  expect(sessions).toHaveAttribute("aria-pressed", "false");
  expect(screen.queryByRole("complementary", { name: "Sessions" })).not.toBeInTheDocument();

  fireEvent.click(manager);
  expect(screen.queryByRole("complementary")).not.toBeInTheDocument();
  expect(manager).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(manager);
  expect(screen.getByRole("complementary", { name: "Plugins and MCP" })).toBeInTheDocument();
  fireEvent.click(settings);
  expect(screen.getByRole("complementary", { name: "Settings" })).toBeInTheDocument();
  expect(screen.queryByRole("complementary", { name: "Plugins and MCP" })).not.toBeInTheDocument();
  expect(manager).toHaveAttribute("aria-pressed", "false");

  const nav = screen.getByRole("navigation", { name: "Activity" });
  expect(nav.textContent ?? "").not.toMatch(BRANDS);
  for (const b of within(nav).getAllByRole("button")) {
    expect(b.getAttribute("aria-label") ?? "").not.toMatch(BRANDS);
    expect(b.getAttribute("title") ?? "").not.toMatch(BRANDS);
  }

  cleanup();
  const icon = render(<Icon name="extensions" />).container.querySelector("svg");
  expect(icon).not.toBeNull();
  expect(icon?.getAttribute("stroke")).toBe("currentColor");
  expect(icon?.getAttribute("aria-hidden")).toBe("true");
});

test("problem_marker_counts", async () => {
  const counted = (entries: [string, { name: string; status: string }[]][]) =>
    mcpProblems(new Map(entries));
  expect(counted([])).toBe(0);
  expect(
    counted([
      [
        "k1",
        [
          { name: "docs", status: "failed" },
          { name: "tracker", status: "needs-auth" },
          { name: "search", status: "connected" },
        ],
      ],
      [
        "k2",
        [
          { name: "docs", status: "failed" },
          { name: "files", status: "pending" },
          { name: "notes", status: "disabled" },
          { name: "misc", status: "unknown" },
        ],
      ],
    ]),
  ).toBe(2);
  expect(
    counted([
      ["k1", [{ name: "docs", status: "connected" }]],
      ["k2", [{ name: "docs", status: "needs-auth" }]],
    ]),
  ).toBe(1);

  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  await waitFor(() => expect(listeners.agentEvent).not.toBeNull());
  expect(managerButton()).toBeInTheDocument();

  ready("k1", "/work/alpha", [
    { name: "docs", status: "failed" },
    { name: "tracker", status: "needs-auth" },
  ]);
  ready("k2", "/work/beta", [
    { name: "docs", status: "failed" },
    { name: "search", status: "connected" },
  ]);
  expect(
    await activity().findByRole("button", {
      name: "Plugins and MCP: docs failed in 2 sessions, tracker needs sign-in in 1 session",
    }),
  ).toBeInTheDocument();

  const props = await openManager();
  act(() => props.onLiveStatus("k1", [row("docs", "connected"), row("tracker", "connected")]));
  expect(
    await activity().findByRole("button", { name: "Plugins and MCP: docs failed in 1 session" }),
  ).toBeInTheDocument();

  act(() => props.onLiveStatus("k2", [row("docs", "connected"), row("search", "connected")]));
  expect(await activity().findByRole("button", { name: "Plugins and MCP" })).toBeInTheDocument();

  act(() => props.onLiveStatus("k2", [row("docs", "failed")]));
  expect(
    await activity().findByRole("button", { name: "Plugins and MCP: docs failed in 1 session" }),
  ).toBeInTheDocument();
  act(() => {
    listeners.agentEvent?.({
      sessionKey: "k2",
      event: { kind: "closed", reason: "agent process exited" },
    });
  });
  expect(await activity().findByRole("button", { name: "Plugins and MCP" })).toBeInTheDocument();
});

test("terminal_tab_shows_title", async () => {
  mocks.ptyList.mockResolvedValue([
    { id: "pty-1", sessionId: "s-1", exited: null },
    { id: "pty-2", sessionId: "", exited: null, title: "Install: tracker" },
  ]);
  await renderApp();
  expect(await screen.findByRole("tab", { name: /Install: tracker/ })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Close Install: tracker" })).toBeInTheDocument();
  await waitFor(() => expect(screen.getAllByText("Terminal")).toHaveLength(1));

  const props = await openManager();
  act(() => props.onOpenTerminal("pty-9", "Sign in: tracker"));
  const tab = await screen.findByRole("tab", { name: /Sign in: tracker/ });
  expect(tab).toHaveTextContent("Sign in: tracker");
  expect(screen.getAllByRole("button", { name: "Close Sign in: tracker" })).toHaveLength(1);
  expect(screen.getAllByRole("button", { name: "Close Install: tracker" })).toHaveLength(1);
  expect(screen.getAllByText("Terminal")).toHaveLength(1);
});
