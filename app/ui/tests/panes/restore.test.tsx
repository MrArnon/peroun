import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { type LiveSession, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const LAYOUT_KEY = "peroun.workspace.layout";

beforeEach(() => {
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
});

afterEach(cleanup);

const holdAgentList = () => {
  let resolve: (s: LiveSession[]) => void = () => {};
  mocks.agentList.mockReturnValue(
    new Promise<LiveSession[]>((r) => {
      resolve = r;
    }),
  );
  return (sessions: LiveSession[]) =>
    act(async () => {
      resolve(sessions);
    });
};

const panes = () => screen.getAllByRole("region", { name: /^Pane \d$/ });

test("first_render_honours_saved_layout_without_start_tab", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1"], active: "chat:k1" }], focus: 0 }),
  );
  const release = holdAgentList();
  render(<App />);

  expect(screen.queryAllByRole("tab")).toHaveLength(0);
  expect(screen.getByRole("heading", { name: "No sessions open" })).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "New session" })).toHaveLength(1);

  await release([live("k1", "/work/alpha", "ready")]);
  const pane1 = await screen.findByRole("region", { name: "Pane 1" });
  expect(within(pane1).getByRole("tab", { name: /alpha/, selected: true })).toBeInTheDocument();
  expect(screen.queryByRole("tab", { name: /Start|Transcript/ })).not.toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "New session" })).toHaveLength(1);
});

test("first_render_has_saved_pane_structure", () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["transcript", "chat:k1"], active: "chat:k1" },
        { tabs: ["chat:k2"], active: "chat:k2" },
      ],
      focus: 1,
    }),
  );
  holdAgentList();
  render(<App />);
  expect(panes()).toHaveLength(2);
  const pane1 = screen.getByRole("region", { name: "Pane 1" });
  expect(within(pane1).getByRole("tab", { name: "Start" })).toBeInTheDocument();
});

test("split_before_restore_survives", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["chat:k1"], active: "chat:k1" },
        { tabs: ["chat:k2"], active: "chat:k2" },
      ],
      focus: 0,
    }),
  );
  const release = holdAgentList();
  render(<App />);
  expect(panes()).toHaveLength(2);
  fireEvent.click(screen.getByRole("button", { name: "Split" }));
  expect(panes()).toHaveLength(3);

  await release([live("k1", "/work/alpha", "ready"), live("k2", "/work/beta", "ready")]);
  await waitFor(() => expect(screen.getAllByRole("tab")).toHaveLength(2));
  expect(panes()).toHaveLength(3);
  const [first, middle, last] = panes();
  expect(within(first).getByRole("tab", { name: /alpha/, selected: true })).toBeInTheDocument();
  expect(within(middle).getByRole("heading", { name: "This pane is empty" })).toBeInTheDocument();
  expect(within(last).getByRole("tab", { name: /beta/, selected: true })).toBeInTheDocument();
});

test("start_tab_is_titled_start", async () => {
  render(<App />);
  const pane1 = await screen.findByRole("region", { name: "Pane 1" });
  const tab = within(pane1).getByRole("tab", { name: "Start", selected: true });
  expect(screen.queryByRole("tab", { name: "Transcript" })).not.toBeInTheDocument();
  const panel = document.getElementById(tab.getAttribute("aria-controls") ?? "") as HTMLElement;
  expect(within(panel).getByRole("button", { name: "Open a recent session" })).toBeInTheDocument();
  expect(within(panel).queryByRole("button", { name: "New session" })).not.toBeInTheDocument();
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  expect(screen.getAllByRole("button", { name: "New session" })).toHaveLength(1);
});

test("restore_without_new_tabs_keeps_closed_sessions_live", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([live("k1", "/work/omega", "closed")]);
  render(<App />);
  const section = await screen.findByRole("region", { name: "Live sessions" });
  expect(await within(section).findByLabelText("omega — Closed")).toBeInTheDocument();
  expect(within(section).getByRole("button", { name: "Remove from Live" })).toBeInTheDocument();
  expect(screen.queryAllByRole("tab")).toHaveLength(0);
});
