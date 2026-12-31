import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { MenuChoice } from "../../src/explorer/ContextMenu";
import { flip, item, items, menuGone, nav, openOn, renderBar, VIEWS } from "../p11-activity/bar";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const KEY = "peroun.activityHidden";
const TICK = "✓";

beforeEach(() => {
  resetApi();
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

const marksOf = (el: HTMLElement) => [...el.querySelectorAll<HTMLElement>(".explorer-menu-mark")];

// The item's one mark, which comes first inside it.
const markOf = (el: HTMLElement): HTMLElement => {
  const marks = marksOf(el);
  expect(marks, "one mark per item").toHaveLength(1);
  const mark = marks[0] as HTMLElement;
  let first: Element | null = el.firstElementChild;
  while (first && first !== mark) first = first.firstElementChild;
  expect(first, "the item starts with its mark").toBe(mark);
  return mark;
};

test("a_shown_button_has_a_tick", async () => {
  await renderBar();
  await flip("Search");
  const menu = await openOn(nav());
  const all = items(menu);
  expect(all).toHaveLength(VIEWS.length);
  for (const el of all) {
    const mark = markOf(el);
    const checked = el.getAttribute("aria-checked") === "true";
    expect(mark.textContent, el.getAttribute("aria-checked") ?? "").toBe(checked ? TICK : "");
  }
  expect(item(menu, "Search")).toHaveAttribute("aria-checked", "false");
  expect(markOf(item(menu, "Search")).textContent).toBe("");
  expect(markOf(item(menu, "Files")).textContent).toBe(TICK);
});

test("the_tick_follows_a_flip", async () => {
  await renderBar();
  let menu = await openOn(nav());
  expect(markOf(item(menu, "Search")).textContent).toBe(TICK);
  act(() => {
    fireEvent.click(item(menu, "Search"));
  });
  await menuGone();

  menu = await openOn(nav());
  expect(item(menu, "Search")).toHaveAttribute("aria-checked", "false");
  expect(markOf(item(menu, "Search")).textContent).toBe("");
  act(() => {
    fireEvent.click(item(menu, "Search"));
  });
  await menuGone();

  menu = await openOn(nav());
  expect(item(menu, "Search")).toHaveAttribute("aria-checked", "true");
  expect(markOf(item(menu, "Search")).textContent).toBe(TICK);
});

test("the_tick_is_hidden_from_the_name", async () => {
  await renderBar();
  await flip("Files");
  const menu = await openOn(nav());
  for (const [, name] of VIEWS) {
    const el = screen.getByRole("menuitemcheckbox", { name });
    expect(el).toHaveAccessibleName(name);
    expect(markOf(el)).toHaveAttribute("aria-hidden", "true");
  }
  expect(items(menu)).toHaveLength(VIEWS.length);
});

test("settings_shows_its_tick_while_disabled", async () => {
  await renderBar();
  const menu = await openOn(nav());
  const settings = item(menu, "Settings");
  expect(settings).toHaveAttribute("aria-disabled", "true");
  expect(settings).toHaveAttribute("aria-checked", "true");
  expect(markOf(settings).textContent).toBe(TICK);
  expect(settings).toHaveAccessibleName("Settings");
});

const menuModule = (await import("../../src/explorer/ContextMenu")) as unknown as Record<
  string,
  unknown
>;
const Menu = (menuModule.ContextMenu ?? menuModule.default) as ComponentType<
  Record<string, unknown>
>;

const showMenu = (choices: MenuChoice[]) => {
  const onClose = vi.fn();
  return render(
    <Menu
      x={40}
      y={40}
      label="Fake menu"
      choices={choices}
      items={choices}
      onClose={onClose}
      close={onClose}
    />,
  );
};

test("radio_items_have_no_mark", () => {
  const radios: MenuChoice[] = [
    { key: "fake-a", label: "Fake alpha", checked: true, run: vi.fn() },
    { key: "fake-b", label: "Fake beta", checked: false, run: vi.fn() },
    { key: "fake-c", label: "Fake gamma", checked: false, kind: "radio", run: vi.fn() },
  ];
  const view = showMenu(radios);
  expect(screen.getAllByRole("menuitemradio")).toHaveLength(3);
  expect(view.baseElement.querySelector(".explorer-menu-mark")).toBeNull();
  cleanup();

  const plain = showMenu([{ key: "fake-plain", label: "Fake plain", run: vi.fn() }]);
  expect(screen.getByRole("menuitem", { name: "Fake plain" })).toBeInTheDocument();
  expect(plain.baseElement.querySelector(".explorer-menu-mark")).toBeNull();
});
