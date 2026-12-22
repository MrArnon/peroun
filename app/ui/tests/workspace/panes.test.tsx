import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { live, mocks, resetApi } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("./helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("./helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("./helpers")).createApiMock());

beforeEach(() => {
  resetApi();
});

afterEach(cleanup);

test("split_up_to_four_panes", async () => {
  render(<App />);
  const split = await screen.findByRole("button", { name: "Split" });
  expect(screen.getAllByRole("region", { name: /^Pane \d$/ })).toHaveLength(1);
  for (const n of [2, 3, 4]) {
    fireEvent.click(split);
    await screen.findByRole("region", { name: `Pane ${n}` });
  }
  expect(screen.getAllByRole("region", { name: /^Pane \d$/ })).toHaveLength(4);
  expect(split).toBeDisabled();
});

test("close_tab_confirms_live_session", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  render(<App />);
  const tab = await screen.findByRole("tab", { name: /alpha/ });
  const close = within(tab.parentElement as HTMLElement).getByRole("button", {
    name: /^Close /,
  });
  fireEvent.click(close);

  const confirm = await screen.findByRole("alertdialog", { name: "Close session?" });
  fireEvent.click(within(confirm).getByRole("button", { name: "Cancel" }));
  expect(mocks.agentClose).not.toHaveBeenCalled();

  fireEvent.click(close);
  const again = await screen.findByRole("alertdialog", { name: "Close session?" });
  fireEvent.click(within(again).getByRole("button", { name: "Close session" }));
  await waitFor(() => expect(mocks.agentClose).toHaveBeenCalledWith("k1"));
});

test("restore_after_reload", async () => {
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "running"),
    live("k3", "/work/gone", "closed"),
  ]);
  mocks.ptyList.mockResolvedValue([{ id: "pty-1", sessionId: "s-1", exited: null }]);
  render(<App />);
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  expect(mocks.ptyList).toHaveBeenCalled();
  await screen.findByRole("tab", { name: /alpha/ });
  expect(screen.getByRole("tab", { name: /beta/ })).toBeInTheDocument();
  expect(screen.queryByRole("tab", { name: /gone/ })).not.toBeInTheDocument();
  await waitFor(() => expect(screen.getAllByRole("tab").length).toBeGreaterThanOrEqual(3));
});
