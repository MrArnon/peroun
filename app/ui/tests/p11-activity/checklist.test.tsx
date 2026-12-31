import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import {
  button,
  closeMenu,
  drawn,
  flip,
  HIDEABLE,
  item,
  items,
  MENU,
  menuGone,
  nav,
  noButton,
  openOn,
  reasonOf,
  renderApp,
  renderBar,
  stored,
  VIEWS,
} from "./bar";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const ALL = VIEWS.map(([, name]) => name);

beforeEach(() => {
  resetApi();
  localStorage.clear();
  window.dispatchEvent(new StorageEvent("storage", { key: "peroun.activityHidden" }));
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  window.dispatchEvent(new StorageEvent("storage", { key: "peroun.activityHidden" }));
});

// An item's text without its tick mark.
const labelOf = (el: HTMLElement) => {
  const copy = el.cloneNode(true) as HTMLElement;
  for (const mark of copy.querySelectorAll(".explorer-menu-mark")) mark.remove();
  return copy.textContent ?? "";
};

const expectChecklist = (menu: HTMLElement, unchecked: string[] = []) => {
  const all = items(menu);
  expect(all).toHaveLength(VIEWS.length);
  all.forEach((el, i) => {
    const name = ALL[i];
    expect(labelOf(el).startsWith(name), `item ${i} is ${name}`).toBe(true);
    expect(el).toHaveAttribute("aria-checked", unchecked.includes(name) ? "false" : "true");
  });
};

test("right_click_opens_the_checklist", async () => {
  await renderBar();
  expect(drawn()).toEqual(ALL);

  const onButton = button("Files");
  fireEvent.contextMenu(onButton, { clientX: 12, clientY: 80 });
  const menu = await screen.findByRole("menu", { name: MENU });
  expectChecklist(menu);
  closeMenu(menu);
  await menuGone();

  // The bar's empty end: the bar itself, outside every button.
  const notPrevented = fireEvent.contextMenu(nav(), { clientX: 12, clientY: 600 });
  expect(notPrevented, "the default menu is prevented").toBe(false);
  expectChecklist(await screen.findByRole("menu", { name: MENU }));
  closeMenu(screen.getByRole("menu", { name: MENU }));
  await menuGone();

  expect(fireEvent.contextMenu(button("Settings")), "prevented on a button too").toBe(false);
  expectChecklist(await screen.findByRole("menu", { name: MENU }));
  cleanup();

  // Through the app.
  await renderApp();
  const menuInApp = await openOn(button("Search"));
  expectChecklist(menuInApp);
  closeMenu(menuInApp);
  await menuGone();
});

test("the_menu_key_opens_it", async () => {
  await renderBar();
  const keys = [
    { key: "F10", code: "F10", shiftKey: true },
    { key: "ContextMenu", code: "ContextMenu" },
  ];
  for (const name of ["Search", "Settings"]) {
    for (const key of keys) {
      const target = button(name);
      act(() => target.focus());
      fireEvent.keyDown(target, key);
      const menu = await screen.findByRole("menu", { name: MENU });
      expectChecklist(menu);
      closeMenu(menu);
      await menuGone();
      await waitFor(() => expect(target, `focus returns to ${name}`).toHaveFocus());
    }
  }

  // Other keys on a button open nothing.
  const files = button("Files");
  act(() => files.focus());
  fireEvent.keyDown(files, { key: "F10", code: "F10" });
  fireEvent.keyDown(files, { key: "a", code: "KeyA" });
  await act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
});

test.each(HIDEABLE.map(([id, name]) => [name, id]))(
  "unticking_hides_a_button: %s",
  async (name, id) => {
    await renderBar();
    const menu = await openOn(button(name));
    const choice = item(menu, name);
    expect(choice).toHaveAttribute("aria-checked", "true");
    expect(choice).not.toHaveAttribute("aria-disabled", "true");
    act(() => {
      fireEvent.click(choice);
    });
    await menuGone();
    await waitFor(() => noButton(name));
    expect(drawn()).toEqual(ALL.filter((n) => n !== name));
    expect(stored()).toEqual([id]);

    // Not drawn means not in the bar's tab order either.
    for (const el of within(nav()).queryAllByRole("button", { hidden: true })) {
      expect(el.textContent?.startsWith(name) ?? false).toBe(false);
    }
  },
);

test.each(HIDEABLE.map(([id, name]) => [name, id]))("ticking_shows_it_again: %s", async (name) => {
  await renderBar();
  await flip(name);
  await waitFor(() => noButton(name));

  const menu = await openOn(nav());
  expectChecklist(menu, [name]);
  act(() => {
    fireEvent.click(item(menu, name));
  });
  await menuGone();
  await waitFor(() => expect(button(name)).toBeInTheDocument());
  expect(drawn()).toEqual(ALL);
  expect(stored() ?? []).toEqual([]);
});

test("unticking_hides_a_button: all five at once leave Settings", async () => {
  await renderBar();
  for (const [, name] of HIDEABLE) await flip(name);
  await waitFor(() => expect(drawn()).toEqual(["Settings"]));
  expect(new Set(stored() as string[])).toEqual(new Set(HIDEABLE.map(([id]) => id)));
  expectChecklist(
    await openOn(button("Settings")),
    HIDEABLE.map(([, n]) => n),
  );
});

test("settings_cannot_be_hidden", async () => {
  await renderBar();
  const menu = await openOn(button("Settings"));
  const settings = item(menu, "Settings");
  expect(settings).toHaveAttribute("aria-checked", "true");
  expect(settings).toHaveAttribute("aria-disabled", "true");
  expect(reasonOf(settings)).toContain("Settings always stays");
  for (const el of items(menu).filter((el) => el !== settings)) {
    expect(reasonOf(el)).not.toContain("Settings always stays");
  }

  fireEvent.click(settings);
  fireEvent.keyDown(settings, { key: "Enter", code: "Enter" });
  fireEvent.keyDown(settings, { key: " ", code: "Space" });
  await act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });
  expect(button("Settings")).toBeInTheDocument();
  expect(drawn()).toEqual(ALL);
  const list = stored();
  expect(list === null || (Array.isArray(list) && !list.includes("settings"))).toBe(true);

  const again = screen.queryByRole("menu", { name: MENU }) ?? (await openOn(nav()));
  expect(item(again, "Settings")).toHaveAttribute("aria-checked", "true");
});
