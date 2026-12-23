import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");
const { default: App } = await import("../../src/App");

beforeEach(() => {
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
});

afterEach(cleanup);

const startPanel = async () => {
  const tab = await screen.findByRole("tab", { name: "Start" });
  return document.getElementById(tab.getAttribute("aria-controls") ?? "") as HTMLElement;
};

test("start_panel_shows_mark_when_nothing_is_open", async () => {
  mocks.agentList.mockResolvedValue([]);
  render(<App />);
  const panel = await startPanel();
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  expect(within(panel).getByRole("img", { name: "Peroun" })).toBeInTheDocument();
  expect(within(panel).getByRole("heading", { name: "No sessions open" })).toBeInTheDocument();
  expect(screen.getAllByRole("img", { name: "Peroun" })).toHaveLength(1);
  expect(screen.getAllByRole("heading", { name: "No sessions open" })).toHaveLength(1);
});

test("start_panel_is_neutral_while_a_session_is_live", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  fireEvent.click(screen.getByRole("tab", { name: "Start" }));
  const panel = await startPanel();
  await waitFor(() =>
    expect(within(panel).getByRole("heading", { name: "Start" })).toBeInTheDocument(),
  );
  expect(within(panel).queryByRole("img", { name: "Peroun" })).not.toBeInTheDocument();
  expect(screen.queryAllByRole("img", { name: "Peroun" }).length).toBeLessThanOrEqual(1);
  expect(screen.queryByRole("heading", { name: "No sessions open" })).not.toBeInTheDocument();
});
