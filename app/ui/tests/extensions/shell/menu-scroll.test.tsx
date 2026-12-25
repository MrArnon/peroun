import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { ActionsMenu } from "../../../src/extensions/parts/ActionsMenu";
import { InstallMenu } from "../../../src/extensions/plugins/InstallMenu";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const focusOptionsFor = (
  spy: { mock: { calls: unknown[][]; contexts: unknown[] } },
  name: string,
) =>
  spy.mock.calls
    .map((args, i) => ({ el: spy.mock.contexts[i] as HTMLElement, options: args[0] }))
    .filter(({ el }) => el.getAttribute("role") === "menuitem" && el.textContent?.includes(name))
    .map(({ options }) => options as FocusOptions | undefined);

test("actions_menu_lets_focus_scroll_the_item_into_view", () => {
  const focus = vi.spyOn(HTMLElement.prototype, "focus");
  render(
    <ActionsMenu
      label="More actions for alpha"
      items={[
        { label: "Update", onSelect: () => {} },
        { label: "Remove", onSelect: () => {} },
      ]}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "More actions for alpha" }));
  fireEvent.keyDown(screen.getByRole("menuitem", { name: "Update" }), { key: "ArrowDown" });
  expect(screen.getByRole("menuitem", { name: "Remove" })).toHaveFocus();
  const calls = [...focusOptionsFor(focus, "Update"), ...focusOptionsFor(focus, "Remove")];
  expect(calls.length).toBeGreaterThan(0);
  for (const options of calls) expect(options?.preventScroll ?? false).toBe(false);
});

test("install_menu_focuses_items_without_scrolling", () => {
  const focus = vi.spyOn(HTMLElement.prototype, "focus");
  render(<InstallMenu name="alpha" folderChosen pending={false} onInstall={() => {}} />);
  fireEvent.click(screen.getByRole("button", { name: "Install alpha" }));
  const items = screen.getAllByRole("menuitem");
  expect(items.length).toBeGreaterThan(1);
  fireEvent.keyDown(items[0], { key: "ArrowDown" });
  expect(items[1]).toHaveFocus();
  const calls = focus.mock.calls.filter(
    (_, i) => (focus.mock.contexts[i] as HTMLElement).getAttribute("role") === "menuitem",
  );
  expect(calls.length).toBeGreaterThan(1);
  for (const [options] of calls) expect(options).toMatchObject({ preventScroll: true });
});
