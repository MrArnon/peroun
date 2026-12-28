import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { changeCounts, ToolCard } from "../../src/chat/ToolCard";
import { finished, lines, TOOLS } from "./fixtures";

afterEach(cleanup);

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 50)));

const toggleOf = (root: HTMLElement) => {
  const expandable = [...root.querySelectorAll<HTMLElement>("[aria-expanded]")];
  expect(expandable.length).toBeGreaterThan(0);
  for (const el of expandable) expect(el).toHaveAttribute("aria-expanded", "false");
  return screen.getByRole("button", { expanded: false });
};

test("every_tool_starts_folded", async () => {
  for (const [index, [name, input]] of TOOLS.entries()) {
    const item = finished(name, input, `t-fake-${index}`);
    const view = render(<ToolCard item={item} />);
    await settle();
    const where = `${name} (${index})`;
    toggleOf(view.container);
    expect(view.container.querySelector("pre"), where).toBeNull();
    expect(screen.queryByRole("figure", { name: "Diff" }), where).toBeNull();
    expect(screen.queryByText("Loading changes…"), where).toBeNull();
    expect(view.container.textContent, where).not.toContain(item.result?.text);
    view.unmount();
  }
});

const counted = (container: HTMLElement) => (container.textContent ?? "").replace(/\s+/g, " ");

test("file_changes_show_their_counts_folded", async () => {
  const file = "/fake/work/fake-plan.md";
  const edit = {
    file_path: file,
    old_string: lines(3, "fake old"),
    new_string: lines(12, "fake new"),
  };
  expect(changeCounts("Edit", edit)).toEqual({ added: 12, removed: 3, lines: null });
  const one = render(<ToolCard item={finished("Edit", edit)} />);
  await settle();
  const text = counted(one.container);
  expect(text).toMatch(/\+12 ?−3/);
  expect(text.indexOf("fake-plan.md")).toBeGreaterThanOrEqual(0);
  expect(text.indexOf("fake-plan.md")).toBeLessThan(text.search(/\+12 ?−3/));
  expect(toggleOf(one.container)).toHaveAccessibleDescription(/12 lines added, 3 removed/);
  expect(screen.queryByRole("figure", { name: "Diff" })).toBeNull();
  one.unmount();

  const multi = {
    file_path: file,
    edits: [
      { old_string: lines(2, "fake old"), new_string: lines(5, "fake new") },
      { old_string: "fake gone", new_string: lines(4, "fake more") },
    ],
  };
  expect(changeCounts("MultiEdit", multi)).toMatchObject({ added: 9, removed: 3 });
  const two = render(<ToolCard item={finished("MultiEdit", multi)} />);
  await settle();
  expect(counted(two.container)).toMatch(/\+9 ?−3/);
  expect(toggleOf(two.container)).toHaveAccessibleDescription(/9 lines added, 3 removed/);
  two.unmount();

  const write = { file_path: file, content: lines(12, "fake written") };
  expect(changeCounts("Write", write)).toEqual({ added: 0, removed: 0, lines: 12 });
  const three = render(<ToolCard item={finished("Write", write)} />);
  await settle();
  const written = counted(three.container);
  expect(written).toContain("12 lines");
  expect(written.indexOf("fake-plan.md")).toBeLessThan(written.indexOf("12 lines"));
  expect(toggleOf(three.container)).toHaveAccessibleDescription(/12 lines/);
  expect(screen.queryByRole("figure", { name: "Diff" })).toBeNull();
  three.unmount();

  expect(changeCounts("Bash", { command: "echo fake" })).toBeNull();
  expect(changeCounts("Read", { file_path: file })).toBeNull();
});
