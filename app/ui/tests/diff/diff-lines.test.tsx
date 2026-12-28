import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { ToolCard } from "../../src/chat/ToolCard";

afterEach(cleanup);

const edit = (oldString: string, newString: string) => ({
  kind: "tool" as const,
  toolUseId: "t-edit",
  name: "Edit",
  input: { file_path: "/work/a.txt", old_string: oldString, new_string: newString },
  result: null,
});

const open = () => fireEvent.click(screen.getByRole("button", { expanded: false }));

const diff = () => screen.getByRole("figure", { name: "Diff" });
const lines = (kind: string) => [...diff().querySelectorAll(`[data-kind="${kind}"]`)];

test("added_and_removed_lines_marked", async () => {
  render(<ToolCard item={edit("alpha\nbravo", "alpha\ncharlie\ndelta")} />);
  open();
  await screen.findByRole("figure", { name: "Diff" });
  const del = lines("del");
  const add = lines("add");
  expect(del).toHaveLength(1);
  expect(del[0].textContent).toContain("bravo");
  expect(add).toHaveLength(2);
  expect(add[0].textContent).toContain("charlie");
  expect(add[1].textContent).toContain("delta");
});

test("changed_words_marked_within_line", async () => {
  render(<ToolCard item={edit("keep\nthe quick fox", "keep\nthe slow fox")} />);
  open();
  await screen.findByRole("figure", { name: "Diff" });
  const removed = [...diff().querySelectorAll('mark[data-change="del"]')];
  const added = [...diff().querySelectorAll('mark[data-change="add"]')];
  expect(removed.map((m) => m.textContent)).toEqual(["quick"]);
  expect(added.map((m) => m.textContent)).toEqual(["slow"]);
  expect(removed[0].closest('[data-kind="del"]')).not.toBeNull();
  expect(added[0].closest('[data-kind="add"]')).not.toBeNull();
});

test("unchanged_lines_unmarked", async () => {
  render(<ToolCard item={edit("keep this\nthe quick fox", "keep this\nthe slow fox")} />);
  open();
  await screen.findByRole("figure", { name: "Diff" });
  const same = lines("same");
  expect(same).toHaveLength(1);
  expect(same[0].textContent).toContain("keep this");
  expect(same[0].querySelectorAll("mark")).toHaveLength(0);
});
