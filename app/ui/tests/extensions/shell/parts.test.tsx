import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { ActionsMenu } from "../../../src/extensions/parts/ActionsMenu";
import { DetailsFrame } from "../../../src/extensions/parts/DetailsFrame";
import { type StatusKind, StatusShape } from "../../../src/extensions/parts/StatusShape";
import { Switch } from "../../../src/extensions/parts/Switch";

afterEach(cleanup);

const KINDS: StatusKind[] = ["ok", "off", "problem", "attention", "busy", "managed", "unknown"];

function ControlledSwitch({ onChange }: { onChange: (next: boolean) => void }) {
  const [on, setOn] = useState(false);
  return (
    <Switch
      checked={on}
      label="Use tracker"
      onChange={(next) => {
        onChange(next);
        setOn(next);
      }}
    />
  );
}

const focused = () => document.activeElement;
const key = (k: string) => fireEvent.keyDown(focused() as Element, { key: k });

test("status_shape_has_text", () => {
  const shapes = new Map<string, StatusKind>();
  for (const kind of KINDS) {
    for (const showText of [true, false]) {
      const text = `State ${kind}`;
      const { container, unmount } = render(
        <StatusShape kind={kind} text={text} showText={showText} />,
      );
      const labels = screen.getAllByText(text);
      expect(
        labels.some((l) => !l.closest("[aria-hidden='true']")),
        kind,
      ).toBe(true);
      expect(container).toHaveTextContent(text);
      const svgs = container.querySelectorAll("svg");
      expect(svgs, kind).toHaveLength(1);
      const svg = svgs[0];
      expect(svg.getAttribute("aria-hidden"), kind).toBe("true");
      expect(svg.outerHTML, kind).toContain("currentColor");
      expect(svg.children.length, kind).toBeGreaterThan(0);
      if (showText) {
        const shape = svg.innerHTML;
        expect(shapes.get(shape), `${kind} shares a shape`).toBeUndefined();
        shapes.set(shape, kind);
      }
      unmount();
    }
  }
  expect(shapes.size).toBe(KINDS.length);

  render(<StatusShape kind="problem" text="Failed" />);
  expect(screen.getByText("Failed")).toBeInTheDocument();
});

test("switch_is_a_switch", () => {
  const onChange = vi.fn();
  render(<ControlledSwitch onChange={onChange} />);
  const control = screen.getByRole("switch", { name: "Use tracker" });
  expect(control.tagName).toBe("BUTTON");
  expect(control).toHaveAttribute("aria-checked", "false");

  fireEvent.click(control);
  expect(onChange).toHaveBeenLastCalledWith(true);
  expect(control).toHaveAttribute("aria-checked", "true");

  fireEvent.click(control);
  expect(onChange).toHaveBeenLastCalledWith(false);
  expect(control).toHaveAttribute("aria-checked", "false");
  expect(onChange).toHaveBeenCalledTimes(2);
  cleanup();

  const locked = vi.fn();
  render(<Switch checked label="Managed plugin" disabled onChange={locked} />);
  const off = screen.getByRole("switch", { name: "Managed plugin" });
  expect(off).toHaveAttribute("aria-checked", "true");
  fireEvent.click(off);
  fireEvent.keyDown(off, { key: " " });
  fireEvent.keyDown(off, { key: "Enter" });
  expect(locked).not.toHaveBeenCalled();
  expect(off).toHaveAttribute("aria-checked", "true");
});

test("actions_menu_keyboard", () => {
  const update = vi.fn();
  const uninstall = vi.fn();
  const details = vi.fn();
  render(
    <ActionsMenu
      label="Actions for tracker"
      items={[
        { label: "Update", onSelect: update },
        { label: "Uninstall", onSelect: uninstall },
        { label: "Show details", onSelect: details },
      ]}
    />,
  );
  const button = screen.getByRole("button", { name: "Actions for tracker" });
  expect(button).toHaveAttribute("aria-haspopup", "menu");
  expect(button).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();

  act(() => button.focus());
  key("Enter");
  expect(button).toHaveAttribute("aria-expanded", "true");
  const menu = screen.getByRole("menu");
  const items = within(menu).getAllByRole("menuitem");
  expect(items.map((i) => i.textContent)).toEqual(["Update", "Uninstall", "Show details"]);
  expect(focused()).toBe(items[0]);

  key("ArrowDown");
  expect(focused()).toBe(items[1]);
  key("ArrowDown");
  expect(focused()).toBe(items[2]);
  key("ArrowUp");
  expect(focused()).toBe(items[1]);
  key("Home");
  expect(focused()).toBe(items[0]);
  key("End");
  expect(focused()).toBe(items[2]);
  key("Home");
  key("ArrowDown");
  expect(focused()).toBe(items[1]);

  key("Enter");
  expect(uninstall).toHaveBeenCalledTimes(1);
  expect(update).not.toHaveBeenCalled();
  expect(details).not.toHaveBeenCalled();
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(button).toHaveAttribute("aria-expanded", "false");

  act(() => button.focus());
  key("Enter");
  expect(focused()).toBe(within(screen.getByRole("menu")).getAllByRole("menuitem")[0]);
  key(" ");
  expect(update).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();

  act(() => button.focus());
  key("Enter");
  key("ArrowDown");
  key("Escape");
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(button).toHaveAttribute("aria-expanded", "false");
  expect(focused()).toBe(button);
  expect(uninstall).toHaveBeenCalledTimes(1);
  expect(details).not.toHaveBeenCalled();
  cleanup();

  const blocked = vi.fn();
  render(
    <ActionsMenu
      label="More actions"
      items={[{ label: "Remove", onSelect: blocked, disabled: true }]}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "More actions" }));
  fireEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Remove" }));
  expect(blocked).not.toHaveBeenCalled();
});

test("details_moves_focus_and_back", () => {
  const onBack = vi.fn();
  render(
    <DetailsFrame title="tracker" backLabel="Back to plugins" onBack={onBack}>
      <p>Version 1.2.0</p>
    </DetailsFrame>,
  );
  const heading = screen.getByRole("heading", { level: 3, name: "tracker" });
  expect(focused()).toBe(heading);
  expect(screen.getByText("Version 1.2.0")).toBeInTheDocument();

  const back = screen.getByRole("button", { name: "Back to plugins" });
  expect(onBack).not.toHaveBeenCalled();
  fireEvent.click(back);
  expect(onBack).toHaveBeenCalledTimes(1);
});
