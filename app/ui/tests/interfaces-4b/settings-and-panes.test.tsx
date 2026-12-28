import { cleanup, render, screen, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetViewerApi, seed, usePlatform } from "../viewer-routing/helpers";
import { resetApi } from "../workspace/helpers";
import { seen } from "./fake-view";

const drops = vi.hoisted(() => [] as { paneId: unknown; onOpen: unknown }[]);

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/table/QueryToolSetting", async () =>
  (await import("./fake-view")).fakeView("QueryToolSetting"),
);
vi.mock("../../src/workspace/drop/PaneDrop", async () => {
  const { createElement } = await import("react");
  const PaneDropTarget = (p: { paneId: string; onOpen: unknown }) => {
    drops.push({ paneId: p.paneId, onOpen: p.onOpen });
    return createElement("div", { "data-testid": "fake-pane-drop", "data-pane": p.paneId });
  };
  return { PaneDropTarget, default: PaneDropTarget };
});

await import("../../src/api");

beforeEach(() => {
  resetApi();
  resetViewerApi();
  drops.length = 0;
  delete seen.props.QueryToolSetting;
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  usePlatform(true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("query_tool_setting_is_mounted", async () => {
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  render(<SettingsView />);
  const heading = await screen.findByRole("heading", { name: "Viewers" });
  const setting = await screen.findByText("Fake QueryToolSetting");
  expect(heading.compareDocumentPosition(setting) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(screen.getAllByText("Fake QueryToolSetting")).toHaveLength(1);
});

test("pane_drop_target_is_mounted", async () => {
  const regions = await seed(
    [
      { tabs: ["chat:k1"], active: "chat:k1" },
      { tabs: ["chat:k2"], active: "chat:k2" },
    ],
    0,
    [
      ["k1", "/work/alpha"],
      ["k2", "/work/beta"],
    ],
  );
  const panes = regions.map((region) => {
    const targets = within(region).getAllByTestId("fake-pane-drop");
    expect(targets).toHaveLength(1);
    return targets[0]?.dataset.pane;
  });
  expect(new Set(panes).size, `${panes}`).toBe(2);
  for (const drop of drops) {
    expect(typeof drop.paneId).toBe("string");
    expect(typeof drop.onOpen).toBe("function");
  }
  expect(drops.map((d) => d.paneId)).toEqual(expect.arrayContaining(panes));
});
