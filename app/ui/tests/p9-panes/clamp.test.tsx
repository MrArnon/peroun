import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { clampWeights } from "../../src/workspace/panes/paneColumns";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";
import {
  fireResizes,
  installPointerAndObserver,
  LAYOUT_KEY,
  removePointerAndObserver,
  savedLayout,
  stubPanesRow,
  widthsOf,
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
  localStorage.clear();
});

const savedWidths = (rootWidth: number) =>
  widthsOf(
    (savedLayout()?.panes ?? []).map((p) => p.size ?? 1),
    rootWidth,
  );

test("weights_are_clamped_on_load_and_resize", async () => {
  // Either reading of `rowPx` (with or without the 4 px divider) leaves 278 px or more.
  const clamped = clampWeights([1.9, 0.1], 1200);
  expect(clamped).toHaveLength(2);
  for (const s of clamped)
    expect((s / (clamped[0] + clamped[1])) * 1200).toBeGreaterThanOrEqual(278);
  const kept = clampWeights([1.2, 0.8], 2000);
  expect(kept[0] / kept[1]).toBeCloseTo(1.5, 3);

  const row = stubPanesRow(1000);
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: ["k1", "k2", "k3"].map((k, i) => ({
        tabs: [`chat:${k}`],
        active: `chat:${k}`,
        size: [2.6, 0.2, 0.2][i],
      })),
      focus: 0,
    }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
    live("k3", "/work/gamma", "ready"),
  ]);
  render(<App />);
  await screen.findByRole("region", { name: "Pane 3" });

  await waitFor(() => {
    const widths = savedWidths(1000);
    expect(widths).toHaveLength(3);
    for (const w of widths) expect(w).toBeGreaterThanOrEqual(279.5);
  });

  row.setWidth(900);
  act(() => fireResizes());
  await waitFor(() => {
    const widths = savedWidths(900);
    expect(widths).toHaveLength(3);
    for (const w of widths) expect(w).toBeGreaterThanOrEqual(279.5);
  });
  expect(savedWidths(900)[0]).toBeGreaterThan(savedWidths(900)[1]);
});
