import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../../theme/harness";
import { listeners, resetApi } from "../../workspace/helpers";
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

test("late_live_status_after_closed_leaves_no_problem", async () => {
  await renderApp();
  await waitFor(() => expect(listeners.agentEvent).not.toBeNull());
  const props = await openManager();

  ready("k1", "/work/alpha", [{ name: "docs", status: "failed" }]);
  expect(
    await activity().findByRole("button", {
      name: "Plugins and MCP: docs failed in 1 session",
    }),
  ).toBeInTheDocument();

  act(() => {
    listeners.agentEvent?.({
      sessionKey: "k1",
      event: { kind: "closed", reason: "agent process exited" },
    });
  });
  expect(await activity().findByRole("button", { name: "Plugins and MCP" })).toBeInTheDocument();

  act(() => props.onLiveStatus("k1", [row("docs", "failed")]));
  expect(managerButton("Plugins and MCP")).toBeInTheDocument();
}, 30000);
