import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetExtApi, resetPanels } from "../extensions/shell/helpers";
import { renderApp } from "../p10-mcp/app";
import {
  button,
  closeMenu,
  drawn,
  flip,
  item,
  items,
  KEY,
  menuGone,
  nav,
  noButton,
  openOn,
  stored,
  VIEWS,
} from "../p11-activity/bar";
import { expectFolded, KEY as FOLDED, toggle } from "../p12-settings/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/shell/helpers")).createExtApiMock(),
);
vi.mock("../../src/workspace/mcpRecheck", () => ({
  startRecheck: () => ({ recheckAll: () => {}, stop: () => {} }),
}));

const TICK = "✓";
const ALL: string[] = VIEWS.map(([, name]) => name);

beforeEach(() => {
  resetApi();
  resetExtApi();
  resetPanels();
  mocks.agentMcpStatus = vi.fn(() => new Promise(() => {}));
  localStorage.clear();
  window.dispatchEvent(new StorageEvent("storage", { key: KEY }));
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  window.dispatchEvent(new StorageEvent("storage", { key: KEY }));
});

const markOf = (el: HTMLElement) => el.querySelector(".explorer-menu-mark")?.textContent ?? null;

// The checklist's ticks, by name, against the buttons the bar draws.
const expectAgree = async () => {
  const menu = await openOn(nav());
  const shown: string[] = drawn();
  for (const el of items(menu)) {
    const name = ALL.find((n) => item(menu, n) === el) ?? "";
    const on = shown.includes(name);
    expect(el, name).toHaveAttribute("aria-checked", on ? "true" : "false");
    expect(markOf(el), name).toBe(on ? TICK : "");
  }
  expect(item(menu, "Settings")).toHaveAttribute("aria-disabled", "true");
  expect(markOf(item(menu, "Settings"))).toBe(TICK);
  closeMenu(menu);
  await menuGone();
};

test("the_activity_ticks_in_settings_end_to_end", async () => {
  await renderApp();
  fireEvent.click(button("Settings"));
  await waitFor(() => expect(toggle("Chat")).toBeInTheDocument());
  await act(async () => {
    fireEvent.click(toggle("Chat"));
  });
  expectFolded(["Chat"]);
  await expectAgree();

  await flip("Search", button("Settings"));
  await waitFor(() => noButton("Search"));
  expect(stored()).toEqual(["search"]);
  expect(drawn()).toEqual(ALL.filter((n) => n !== "Search"));
  expect(button("Settings")).toHaveAttribute("aria-pressed", "true");
  expectFolded(["Chat"]);
  expect(JSON.parse(localStorage.getItem(FOLDED) ?? "null")).toEqual(["chat"]);
  await expectAgree();

  await flip("Search");
  await waitFor(() => expect(button("Search")).toBeInTheDocument());
  expect(stored() ?? []).toEqual([]);
  expect(drawn()).toEqual(ALL);
  expect(screen.getByRole("heading", { name: "Chat", level: 3 })).toBeInTheDocument();
  expectFolded(["Chat"]);
  await expectAgree();
});
