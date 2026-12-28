import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import {
  columnOf,
  installPointerAndObserver,
  removePointerAndObserver,
  stubPanesRow,
} from "../p9-panes/helpers";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
// The dividers' chunk never shows anything, as when it fails to load.
vi.mock("../../src/workspace/panes/PaneDividers", () => ({ default: () => null }));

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

test("panes_keep_their_columns_without_the_dividers", async () => {
  render(<App />);
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  fireEvent.click(await screen.findByRole("button", { name: "Split" }));
  fireEvent.click(await screen.findByRole("button", { name: "Split" }));
  await screen.findByRole("region", { name: "Pane 3" });
  const columns = [1, 2, 3].map((n) => columnOf(screen.getByRole("region", { name: `Pane ${n}` })));
  expect(columns).toEqual([1, 3, 5]);
});
