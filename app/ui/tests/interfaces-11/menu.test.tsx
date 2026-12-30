import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, expect, test, vi } from "vitest";
import type { MenuChoice } from "../../src/explorer/ContextMenu";

afterEach(cleanup);

type Props = Record<string, unknown>;

const menuModule = (await import("../../src/explorer/ContextMenu")) as unknown as Record<
  string,
  unknown
>;
const Menu = (menuModule.ContextMenu ?? menuModule.default) as ComponentType<Props>;

const REASON = "Fake reason it cannot be picked";

// The menu as its callers draw it: at a point, with its choices and a close callback.
function show(choices: MenuChoice[]) {
  const onClose = vi.fn();
  const view = render(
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
  return { onClose, view };
}

const closed = (onClose: ReturnType<typeof vi.fn>) =>
  onClose.mock.calls.length > 0 || screen.queryByRole("menu") === null;

const choice = (over: Partial<MenuChoice> & { key: string; label: string }): MenuChoice => ({
  run: vi.fn(),
  ...over,
});

test("checkbox_items_are_menuitemcheckbox", async () => {
  const on = choice({ key: "fake-on", label: "Fake on", checked: true, kind: "checkbox" });
  const off = choice({ key: "fake-off", label: "Fake off", checked: false, kind: "checkbox" });
  const plain = choice({ key: "fake-plain", label: "Fake plain" });
  const { onClose } = show([on, off, plain]);

  const shown = screen.getByRole("menuitemcheckbox", { name: /^Fake on/ });
  expect(shown).toHaveAttribute("aria-checked", "true");
  expect(screen.getByRole("menuitemcheckbox", { name: /^Fake off/ })).toHaveAttribute(
    "aria-checked",
    "false",
  );
  expect(screen.queryAllByRole("menuitemradio")).toHaveLength(0);
  const item = screen.getByRole("menuitem", { name: /^Fake plain/ });
  expect(item).not.toHaveAttribute("aria-checked");

  await act(async () => {
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: /^Fake off/ }));
  });
  expect(off.run).toHaveBeenCalledTimes(1);
  expect(on.run).not.toHaveBeenCalled();
  expect(closed(onClose), "the pick closes the menu").toBe(true);
});

test("radio_items_stay_radio", async () => {
  const picked = choice({ key: "fake-a", label: "Fake alpha", checked: true });
  const other = choice({ key: "fake-b", label: "Fake beta", checked: false });
  const named = choice({ key: "fake-c", label: "Fake gamma", checked: false, kind: "radio" });
  const { onClose } = show([picked, other, named]);

  expect(screen.queryAllByRole("menuitemcheckbox")).toHaveLength(0);
  expect(screen.getByRole("menuitemradio", { name: /^Fake alpha/ })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  for (const name of [/^Fake beta/, /^Fake gamma/]) {
    expect(screen.getByRole("menuitemradio", { name })).toHaveAttribute("aria-checked", "false");
  }

  await act(async () => {
    fireEvent.click(screen.getByRole("menuitemradio", { name: /^Fake gamma/ }));
  });
  expect(named.run).toHaveBeenCalledTimes(1);
  expect(closed(onClose), "the pick closes the menu").toBe(true);
});

test("checkbox_items_are_menuitemcheckbox: a disabled item says why", async () => {
  const blocked = choice({
    key: "fake-blocked",
    label: "Fake blocked",
    checked: true,
    kind: "checkbox",
    disabled: REASON,
  });
  const noted = choice({
    key: "fake-noted",
    label: "Fake noted",
    checked: false,
    kind: "checkbox",
    hint: "Shown while it has a problem",
  });
  const { onClose } = show([blocked, noted]);

  const item = screen.getByRole("menuitemcheckbox", { name: /^Fake blocked/ });
  expect(item).toHaveAttribute("aria-disabled", "true");
  expect(item).toHaveAccessibleDescription(new RegExp(REASON));
  await act(async () => {
    fireEvent.click(item);
  });
  expect(blocked.run).not.toHaveBeenCalled();

  const hinted = screen.getByRole("menuitemcheckbox", { name: /^Fake noted/ });
  expect(hinted.textContent).toContain("Shown while it has a problem");
  expect(hinted).not.toHaveAttribute("aria-disabled", "true");
  await act(async () => {
    fireEvent.click(hinted);
  });
  expect(noted.run).toHaveBeenCalledTimes(1);
  expect(closed(onClose)).toBe(true);
});
