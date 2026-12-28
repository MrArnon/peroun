import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { ToolCard } from "../../src/chat/ToolCard";

afterEach(cleanup);

const tool = (name: string, input: unknown) => ({
  kind: "tool" as const,
  toolUseId: `t-${name}`,
  name,
  input,
  result: null,
});

const open = () => fireEvent.click(screen.getByRole("button", { expanded: false }));

const gutters = () =>
  [...screen.getByRole("figure", { name: "Diff" }).querySelectorAll(".diff-gutter")].map(
    (g) => g.textContent,
  );

test("write_numbers_the_lines_of_the_whole_file", async () => {
  render(
    <ToolCard item={tool("Write", { file_path: "/work/a.txt", content: "one\ntwo\nthree" })} />,
  );
  open();
  await screen.findByRole("figure", { name: "Diff" });
  expect(gutters()).toEqual(["1", "2", "3"]);
  expect(screen.getByText("+ two")).toBeInTheDocument();
});

test("edit_and_multiedit_show_only_markers", async () => {
  render(
    <ToolCard
      item={tool("Edit", {
        file_path: "/work/a.txt",
        old_string: "keep\nold",
        new_string: "keep\nnew",
      })}
    />,
  );
  open();
  await screen.findByRole("figure", { name: "Diff" });
  expect(gutters()).toEqual([]);
  expect(screen.getByText("- old")).toBeInTheDocument();
  expect(screen.getByText("+ new")).toBeInTheDocument();
  expect(screen.getByRole("figure", { name: "Diff" })).toHaveClass("diff-plain");
  cleanup();

  render(
    <ToolCard
      item={tool("MultiEdit", {
        file_path: "/work/a.txt",
        edits: [{ old_string: "a", new_string: "b" }],
      })}
    />,
  );
  open();
  await screen.findByRole("figure", { name: "Diff" });
  expect(gutters()).toEqual([]);
  expect(screen.getByText("+ b")).toBeInTheDocument();
});
