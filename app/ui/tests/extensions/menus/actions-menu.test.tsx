import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { ActionsMenu } from "../../../src/extensions/parts/ActionsMenu";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const NAME = "More actions for alpha";

const renderMenu = () => {
  const update = vi.fn();
  const remove = vi.fn();
  const details = vi.fn();
  const view = render(
    <div>
      <div data-scroll="box" style={{ overflow: "auto", height: 80 }}>
        <ActionsMenu
          label={NAME}
          items={[
            { label: "Update", onSelect: update },
            { label: "Remove", onSelect: remove },
            { label: "Show details", onSelect: details },
          ]}
        />
      </div>
      <div data-scroll="elsewhere" style={{ overflow: "auto", height: 80 }}>
        Other content
      </div>
    </div>,
  );
  return {
    ...view,
    update,
    remove,
    details,
    button: screen.getByRole("button", { name: NAME }),
    box: view.container.querySelector<HTMLElement>("[data-scroll='box']") as HTMLElement,
    elsewhere: view.container.querySelector<HTMLElement>(
      "[data-scroll='elsewhere']",
    ) as HTMLElement,
  };
};

const rect = (top: number, bottom: number, right: number) =>
  ({
    top,
    bottom,
    right,
    left: right - 32,
    width: 32,
    height: bottom - top,
    x: right - 32,
    y: top,
  }) as DOMRect;

const layerOf = () => screen.getByRole("menu").parentElement as HTMLElement;
const focused = () => document.activeElement;
const key = (k: string, shiftKey = false) =>
  fireEvent.keyDown(focused() as Element, { key: k, shiftKey });
const items = () => within(screen.getByRole("menu")).getAllByRole("menuitem");

const expectClosedOn = (button: HTMLElement) => {
  expect(screen.queryByRole("menu")).toBeNull();
  expect(button).toHaveAttribute("aria-expanded", "false");
  expect(focused()).toBe(button);
};

test("actions_menu_renders_outside_its_scroll_box", () => {
  const { button, box, container } = renderMenu();
  fireEvent.click(button);
  const menu = screen.getByRole("menu");
  expect(box.contains(menu)).toBe(false);
  expect(container.contains(menu)).toBe(false);
  expect(menu.parentElement).toHaveClass("ext-menu-layer");
  expect(focused()).toBe(screen.getByRole("menuitem", { name: "Update" }));
});

test("actions_menu_opens_below_or_flips_above", () => {
  vi.spyOn(document.documentElement, "clientWidth", "get").mockReturnValue(1000);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(120);
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(180);
  const { button } = renderMenu();
  const at = vi.spyOn(button, "getBoundingClientRect");

  at.mockReturnValue(rect(100, 124, 600));
  fireEvent.click(button);
  let layer = layerOf();
  expect(layer.style.top).toBe("124px");
  expect(layer.style.right).toBe("400px");
  fireEvent.keyDown(screen.getByRole("menuitem", { name: "Update" }), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();

  at.mockReturnValue(rect(window.innerHeight - 40, window.innerHeight - 16, 600));
  fireEvent.click(button);
  layer = layerOf();
  expect(layer.style.top).toBe(`${window.innerHeight - 40 - 120}px`);
  expect(layer.style.right).toBe("400px");
});

test("actions_menu_stays_inside_the_left_edge", () => {
  vi.spyOn(document.documentElement, "clientWidth", "get").mockReturnValue(1000);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(120);
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(180);
  const { button } = renderMenu();
  vi.spyOn(button, "getBoundingClientRect").mockReturnValue(rect(100, 124, 100));
  fireEvent.click(button);
  const layer = layerOf();
  expect(layer.style.right).toBe("820px");
  expect(layer.style.top).toBe("124px");
});

test("actions_menu_closes_on_ancestor_scroll_and_resize", () => {
  const { button, box } = renderMenu();
  fireEvent.click(button);
  expect(screen.getByRole("menu")).toBeInTheDocument();
  fireEvent.scroll(box);
  expectClosedOn(button);

  fireEvent.click(button);
  expect(screen.getByRole("menu")).toBeInTheDocument();
  fireEvent(window, new Event("resize"));
  expectClosedOn(button);

  fireEvent.click(button);
  expect(screen.getByRole("menu")).toBeInTheDocument();
  fireEvent.scroll(document);
  expectClosedOn(button);
});

test("actions_menu_stays_open_when_unrelated_content_scrolls", () => {
  const { button, elsewhere, update, remove, details } = renderMenu();
  fireEvent.click(button);
  fireEvent.scroll(elsewhere);
  expect(screen.getByRole("menu")).toBeInTheDocument();
  fireEvent.scroll(screen.getByRole("menuitem", { name: "Remove" }));
  expect(screen.getByRole("menu")).toBeInTheDocument();
  expect(button).toHaveAttribute("aria-expanded", "true");
  for (const fn of [update, remove, details]) expect(fn).not.toHaveBeenCalled();
});

test("tab_and_escape_return_to_the_button", () => {
  const { button, update, remove, details } = renderMenu();

  fireEvent.click(button);
  expect(focused()).toBe(items()[0]);
  key("Tab");
  expectClosedOn(button);

  fireEvent.click(button);
  key("ArrowDown");
  expect(focused()).toBe(items()[1]);
  key("Tab", true);
  expectClosedOn(button);

  fireEvent.click(button);
  key("ArrowDown");
  key("Escape");
  expectClosedOn(button);
  for (const fn of [update, remove, details]) expect(fn).not.toHaveBeenCalled();

  act(() => button.focus());
  key("Enter");
  expect(button).toHaveAttribute("aria-expanded", "true");
  const all = items();
  expect(all.map((i) => i.textContent)).toEqual(["Update", "Remove", "Show details"]);
  expect(focused()).toBe(all[0]);
  key("ArrowDown");
  expect(focused()).toBe(all[1]);
  key("ArrowDown");
  expect(focused()).toBe(all[2]);
  key("ArrowDown");
  expect(focused()).toBe(all[0]);
  key("ArrowUp");
  expect(focused()).toBe(all[2]);
  key("ArrowUp");
  expect(focused()).toBe(all[1]);
  key("Home");
  expect(focused()).toBe(all[0]);
  key("End");
  expect(focused()).toBe(all[2]);
  key("Home");
  key("ArrowDown");
  key("Enter");
  expect(remove).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("menu")).toBeNull();
  expect(button).toHaveAttribute("aria-expanded", "false");

  act(() => button.focus());
  key(" ");
  expect(focused()).toBe(items()[0]);
  key(" ");
  expect(update).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("menu")).toBeNull();

  act(() => button.focus());
  key("ArrowDown");
  expect(focused()).toBe(items()[0]);
  key("Escape");
  expectClosedOn(button);

  key("ArrowUp");
  expect(focused()).toBe(items()[2]);
  key("Escape");
  expectClosedOn(button);
  expect(remove).toHaveBeenCalledTimes(1);
  expect(update).toHaveBeenCalledTimes(1);
  expect(details).not.toHaveBeenCalled();
});
