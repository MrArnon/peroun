import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { installPointerAndObserver, removePointerAndObserver, stubPanesRow } from "./helpers";

const chunk = vi.hoisted(() => ({ loads: 0 }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/workspace/panes/PaneDividers", async (importOriginal) => {
  chunk.loads += 1;
  return importOriginal();
});

beforeEach(() => {
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
  installPointerAndObserver();
  stubPanesRow(3000);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  removePointerAndObserver();
});

const paneDividers = () => screen.queryAllByRole("separator", { name: /^Resize panes / });

test("one_pane_loads_no_dividers", async () => {
  render(<App />);
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  await screen.findByRole("region", { name: "Pane 1" });
  const split = await screen.findByRole("button", { name: "Split" });
  await act(() => new Promise((r) => setTimeout(r, 300)));
  expect(screen.getAllByRole("region", { name: /^Pane \d$/ })).toHaveLength(1);
  expect(chunk.loads).toBe(0);
  expect(paneDividers()).toHaveLength(0);

  fireEvent.click(split);
  await screen.findByRole("region", { name: "Pane 2" });
  await waitFor(() => expect(paneDividers()).toHaveLength(1));
  expect(chunk.loads).toBeGreaterThanOrEqual(1);
});
