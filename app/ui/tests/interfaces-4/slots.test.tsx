import { cleanup, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerView", () => {
  const ViewerView = () => <p>Fake viewer view</p>;
  return { ViewerView, default: ViewerView };
});

const SWITCH = "Shift+Tab in the message box changes the mode";

beforeEach(() => {
  vi.resetModules();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("settings_view_is_a_lazy_chunk", async () => {
  const { SettingsSlot } = (await import("../../src/workspace/SettingsSlot")) as unknown as {
    SettingsSlot: ComponentType;
  };
  render(<SettingsSlot />);
  expect(screen.getByRole("status")).toHaveTextContent("Loading settings…");
  expect(await screen.findByRole("checkbox", { name: SWITCH })).toBeInTheDocument();
  expect(screen.queryByText("Loading settings…")).not.toBeInTheDocument();
});

test("viewer_slot_is_lazy", async () => {
  const { ViewerSlot } = await import("../../src/viewer/ViewerSlot");
  render(
    <ViewerSlot
      path="/fake/repo/alpha.ts"
      line={null}
      mode="file"
      cwd={null}
      visible
      epoch={0}
      openFile={vi.fn()}
    />,
  );
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  expect(await screen.findByText("Fake viewer view")).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
});

test("open_links_setting_defaults_on", async () => {
  const links = await import("../../src/viewer/openFile");
  expect(links.OPEN_LINKS_KEY).toBe("peroun.viewer.openLinks");
  expect(links.linksOpenInViewer()).toBe(true);
  links.setLinksOpenInViewer(false);
  expect(links.linksOpenInViewer()).toBe(false);
  expect(localStorage.getItem(links.OPEN_LINKS_KEY)).toBe("system");
  links.setLinksOpenInViewer(true);
  expect(links.linksOpenInViewer()).toBe(true);
  expect(localStorage.getItem(links.OPEN_LINKS_KEY)).toBe("viewer");
});

test("open_links_setting_survives_storage_failure", async () => {
  const links = await import("../../src/viewer/openFile");
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("fake storage failure");
  });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("fake storage failure");
  });
  expect(links.linksOpenInViewer()).toBe(true);
  expect(() => links.setLinksOpenInViewer(false)).not.toThrow();
  expect(links.linksOpenInViewer()).toBe(true);
});
