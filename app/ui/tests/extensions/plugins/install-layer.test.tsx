import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { resetApi } from "../../workspace/helpers";
import { available, type FakeJobs, fakeJobs, handlers, list, ok, resetExtApi } from "./helpers";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

let jobs: FakeJobs;

beforeEach(() => {
  resetApi();
  resetExtApi();
  jobs = fakeJobs();
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(list([], withAvailable ? [available("formatter")] : []));
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const props = (): PanelProps => ({
  folder: "/work/alpha",
  jobs: jobs as unknown as PanelProps["jobs"],
  visible: true,
  onOpenTerminal: vi.fn(),
});

const openMenu = async () => {
  render(<PluginsPanel {...props()} />);
  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  const button = await screen.findByRole("button", { name: "Install formatter" });
  return button;
};

const rect = (top: number, bottom: number, right: number) =>
  ({ top, bottom, right, left: right - 80, width: 80, height: bottom - top }) as DOMRect;

test("install_menu_renders_outside_the_scroll_box", async () => {
  const button = await openMenu();
  fireEvent.click(button);
  const menu = screen.getByRole("menu", { name: "Install formatter" });
  const scroller = screen.getByRole("list", { name: "Available plugins" }).closest(".plg-scroll");
  expect(scroller).not.toBeNull();
  expect(scroller?.contains(menu)).toBe(false);
  expect(menu.closest(".plg-panel")).not.toBeNull();
  expect(document.activeElement).toBe(
    screen.getByRole("menuitem", { name: "For you, everywhere" }),
  );
});

test("install_menu_opens_below_or_flips_above_its_button", async () => {
  vi.spyOn(document.documentElement, "clientWidth", "get").mockReturnValue(1000);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(120);
  const button = await openMenu();
  const at = vi.spyOn(button, "getBoundingClientRect");

  at.mockReturnValue(rect(100, 124, 600));
  fireEvent.click(button);
  let layer = screen.getByRole("menu").parentElement as HTMLElement;
  expect(layer.style.top).toBe("124px");
  expect(layer.style.right).toBe("400px");
  fireEvent.keyDown(screen.getByRole("menuitem", { name: "For you, everywhere" }), {
    key: "Escape",
  });

  at.mockReturnValue(rect(window.innerHeight - 40, window.innerHeight - 16, 600));
  fireEvent.click(button);
  layer = screen.getByRole("menu").parentElement as HTMLElement;
  expect(layer.style.top).toBe(`${window.innerHeight - 40 - 120}px`);
});

test("install_menu_closes_on_scroll_and_tab_returns_to_button", async () => {
  const button = await openMenu();
  fireEvent.click(button);
  const scroller = screen.getByRole("list", { name: "Available plugins" }).closest(".plg-scroll");
  fireEvent.scroll(scroller as Element);
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(button);

  fireEvent.click(button);
  fireEvent.keyDown(screen.getByRole("menuitem", { name: "For you, everywhere" }), {
    key: "Tab",
    shiftKey: true,
  });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(button);
});

test("install_menu_holds_only_items", async () => {
  render(<PluginsPanel {...props()} folder={null} />);
  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  fireEvent.click(await screen.findByRole("button", { name: "Install formatter" }));
  const menu = screen.getByRole("menu", { name: "Install formatter" });
  for (const child of Array.from(menu.children)) {
    expect(child).toHaveAttribute("role", "menuitem");
  }
  const hint = screen.getByText("Choose a folder first");
  expect(menu.contains(hint)).toBe(false);
  expect(
    screen.getByRole("menuitem", { name: "For you, in this folder" }),
  ).toHaveAccessibleDescription("Choose a folder first");
  fireEvent.pointerDown(hint);
  expect(screen.getByRole("menu")).toBeInTheDocument();
});

test("install_menu_stays_open_when_unrelated_content_scrolls", async () => {
  const elsewhere = document.createElement("div");
  document.body.append(elsewhere);
  const button = await openMenu();
  fireEvent.click(button);
  fireEvent.scroll(elsewhere);
  expect(screen.getByRole("menu", { name: "Install formatter" })).toBeInTheDocument();
  fireEvent.scroll(screen.getByRole("menuitem", { name: "For you, everywhere" }));
  expect(screen.getByRole("menu")).toBeInTheDocument();
  elsewhere.remove();
});

test("install_menu_closes_when_the_page_or_an_ancestor_scrolls", async () => {
  const button = await openMenu();
  fireEvent.click(button);
  fireEvent.scroll(document);
  expect(screen.queryByRole("menu")).toBeNull();

  fireEvent.click(button);
  fireEvent.scroll(button.closest(".plg-panel") as Element);
  expect(screen.queryByRole("menu")).toBeNull();
});
