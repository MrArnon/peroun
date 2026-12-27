import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import { ICON_NAMES, Icon, type IconName } from "../../src/ui/icons";

const NAMES: IconName[] = [
  "sessions",
  "settings",
  "chat",
  "terminal",
  "transcript",
  "close",
  "split",
  "plus",
  "search",
  "send",
  "stop",
  "check",
  "error",
  "spinner",
  "file",
  "folder",
  "branch",
  "chevron-right",
  "chevron-down",
  "warning",
  "info",
  "dot",
];

test("every_icon_renders_svg_current_color", () => {
  expect(NAMES).toHaveLength(22);
  for (const name of NAMES) {
    const { container, unmount } = render(<Icon name={name} />);
    const svg = container.querySelector("svg");
    expect(svg, name).not.toBeNull();
    expect(svg!.getAttribute("width"), name).toBe("16");
    expect(svg!.getAttribute("height"), name).toBe("16");
    expect(svg!.getAttribute("viewBox"), name).toBe("0 0 16 16");
    expect(svg!.getAttribute("stroke"), name).toBe("currentColor");
    expect(svg!.getAttribute("fill"), name).toBe("none");
    expect(svg!.children.length, name).toBeGreaterThan(0);
    unmount();
  }
});

test("icon_decorative_by_default_and_titled_when_named", () => {
  const plain = render(<Icon name="close" />);
  const decorative = plain.container.querySelector("svg")!;
  expect(decorative.getAttribute("aria-hidden")).toBe("true");
  expect(decorative.getAttribute("role")).toBeNull();
  expect(decorative.querySelector("title")).toBeNull();
  plain.unmount();

  const titled = render(<Icon name="close" title="Close tab" />);
  const svg = titled.container.querySelector("svg")!;
  expect(svg.getAttribute("role")).toBe("img");
  expect(svg.getAttribute("aria-hidden")).toBeNull();
  expect(svg.querySelector("title")?.textContent).toBe("Close tab");
});

test("icon_set_is_within_its_cap", () => {
  const names: readonly IconName[] = ICON_NAMES;
  expect(names).toContain("config");
  expect(names.length).toBeLessThanOrEqual(27);
  expect(new Set(names).size, "no name repeats").toBe(names.length);
  for (const name of NAMES) expect(names, name).toContain(name);
  for (const name of names) {
    const { container, unmount } = render(<Icon name={name} />);
    const svg = container.querySelector("svg");
    expect(svg?.children.length ?? 0, name).toBeGreaterThan(0);
    unmount();
  }
});
