import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { paneColumns } from "../../src/workspace/panes/paneColumns";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { mountDividers } from "./harness";
import {
  columnOf,
  installPointerAndObserver,
  removePointerAndObserver,
  stubPanesRow,
  valueNow,
} from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
  installPointerAndObserver();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  removePointerAndObserver();
});

const paneDividers = () => screen.queryAllByRole("separator", { name: /^Resize panes / });

test("dividers_between_panes", async () => {
  expect(paneColumns([2, 1])).toBe("minmax(0, 2fr) 4px minmax(0, 1fr)");
  expect(paneColumns([1])).toBe("minmax(0, 1fr)");
  expect(paneColumns([1, 1, 1])).toBe("minmax(0, 1fr) 4px minmax(0, 1fr) 4px minmax(0, 1fr)");
  expect(paneColumns([1.5, 0.5])).toBe("minmax(0, 1.5fr) 4px minmax(0, 0.5fr)");

  stubPanesRow(3000);
  render(<App />);
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  const split = await screen.findByRole("button", { name: "Split" });
  fireEvent.click(split);
  await screen.findByRole("region", { name: "Pane 2" });
  fireEvent.click(split);
  await screen.findByRole("region", { name: "Pane 3" });

  await waitFor(() => expect(paneDividers()).toHaveLength(2));
  const [first, second] = paneDividers();
  expect(first).toHaveAccessibleName("Resize panes 1 and 2");
  expect(second).toHaveAccessibleName("Resize panes 2 and 3");
  expect(columnOf(first)).toBe(2);
  expect(columnOf(second)).toBe(4);
});

test("divider_is_a_named_separator", () => {
  const m = mountDividers([1.5, 0.5, 1], 3000);
  const first = m.divider(1);
  const second = m.divider(2);
  for (const d of [first, second]) {
    expect(d).toHaveAttribute("role", "separator");
    expect(d).toHaveAttribute("aria-orientation", "vertical");
    expect(d).toHaveAttribute("aria-valuemin", "0");
    expect(d).toHaveAttribute("aria-valuemax", "100");
    expect(d).toHaveAttribute("tabindex", "0");
    d.focus();
    expect(document.activeElement).toBe(d);
  }
  expect(first).toHaveAccessibleName("Resize panes 1 and 2");
  expect(second).toHaveAccessibleName("Resize panes 2 and 3");
  expect(valueNow(first)).toBeCloseTo(75, 0);
  expect(valueNow(second)).toBeCloseTo(100 / 3, 0);
  expect(mountDividers([1, 1], 1000).divider(1)).toHaveAttribute("aria-valuenow", "50");
});
