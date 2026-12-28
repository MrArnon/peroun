import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";
import { ToolCard } from "../../src/chat/ToolCard";

afterEach(cleanup);

type Action = Parameters<typeof reduce>[1];
type ToolItem = Extract<ChatState["items"][number], { kind: "tool" }>;

const ev = (event: Record<string, unknown>) => event as unknown as Action;

const run = (actions: Action[], from: ChatState = initialChatState()) =>
  actions.reduce<ChatState>((state, action) => reduce(state, action), from);

const toolItems = (state: ChatState) =>
  state.items.filter((item): item is ToolItem => item.kind === "tool");

const tool = (name: string, input: unknown, id = `t-${name}`) => ({
  kind: "tool" as const,
  toolUseId: id,
  name,
  input,
  result: null,
});

// Lines may wrap changed words in marks, so match each line's whole text.
const line = (text: string) => (_: string, el: Element | null) =>
  el?.hasAttribute("data-kind") === true && el.textContent?.replace(/\s+/g, " ").trim() === text;

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 50)));

const open = () => fireEvent.click(screen.getByRole("button", { expanded: false }));

const diffs = () => screen.queryAllByRole("figure", { name: "Diff" });

test("tool_updates_replace_the_items_name_and_input", () => {
  const start = run([
    ev({
      kind: "assistantMessage",
      messageId: "m-fake-1",
      blocks: [
        {
          type: "toolUse",
          id: "call-fake-1",
          name: "Tool",
          input: { title: "Fake lookup", kind: "other" },
        },
      ],
    }),
  ]);
  expect(toolItems(start)).toHaveLength(1);

  const input = { title: "Read notes", kind: "read", file_path: "/fake/work/notes.txt" };
  const updated = reduce(
    start,
    ev({ kind: "toolUpdate", toolUseId: "call-fake-1", name: "Read", input }),
  );
  expect(updated.items).toHaveLength(start.items.length);
  expect(toolItems(updated)[0]).toMatchObject({
    toolUseId: "call-fake-1",
    name: "Read",
    input,
    result: null,
  });

  const unknown = reduce(
    updated,
    ev({ kind: "toolUpdate", toolUseId: "call-fake-missing", name: "Run", input: {} }),
  );
  expect(unknown.items).toEqual(updated.items);

  const view = render(<ToolCard item={toolItems(start)[0]} />);
  expect(view.container.textContent).toContain("Fake lookup");
  view.rerender(<ToolCard item={toolItems(updated)[0]} />);
  expect(view.container.textContent).toContain("Read");
  expect(view.container.textContent).toContain("notes.txt");
  expect(view.container.textContent).not.toContain("Fake lookup");
});

test("tool_card_summary_falls_back_to_the_title", () => {
  const view = render(
    <ToolCard item={tool("Tool", { title: "Fake custom step", kind: "other" })} />,
  );
  expect(screen.getByText(/Fake custom step/)).toBeInTheDocument();
  view.unmount();

  render(<ToolCard item={tool("Search", { title: "Fake search for widgets", kind: "search" })} />);
  expect(screen.getByText(/Fake search for widgets/)).toBeInTheDocument();
});

test("tool_card_shows_the_note_and_no_empty_diff", async () => {
  const left = render(
    <ToolCard
      item={tool("Edit", {
        title: "Edit /fake/work/big.txt (diff too large to show)",
        kind: "edit",
        file_path: "/fake/work/big.txt",
        note: "diff too large to show",
      })}
    />,
  );
  open();
  await settle();
  const text = left.container.textContent ?? "";
  expect(text).toContain("big.txt");
  const note = left.container.querySelector(".tool-note");
  expect(note?.textContent?.trim()).toBe("(diff too large to show)");
  expect(text.indexOf("big.txt")).toBeLessThan(text.indexOf("(diff too large to show)"));
  expect(diffs()).toHaveLength(0);
  left.unmount();

  const multi = render(
    <ToolCard
      item={tool("MultiEdit", {
        title: "Edit /fake/work/a.txt (and 1 other file)",
        kind: "edit",
        file_path: "/fake/work/a.txt",
        edits: [
          { old_string: "alpha", new_string: "omega" },
          { old_string: "", new_string: "fresh" },
        ],
        note: "and 1 other file",
      })}
    />,
  );
  open();
  await screen.findAllByRole("figure", { name: "Diff" });
  expect(screen.getByText(line("- alpha"))).toBeInTheDocument();
  expect(screen.getByText(line("+ omega"))).toBeInTheDocument();
  expect(screen.getByText(line("+ fresh"))).toBeInTheDocument();
  expect(multi.container.querySelector(".tool-note")?.textContent?.trim()).toBe(
    "(and 1 other file)",
  );
});

test("acp_diffs_render_in_the_diff_view", async () => {
  const edit = render(
    <ToolCard
      item={tool("Edit", {
        title: "Edit /fake/work/one.txt",
        kind: "edit",
        file_path: "/fake/work/one.txt",
        old_string: "one\ntwo",
        new_string: "one\nthree",
      })}
    />,
  );
  open();
  const editDiff = await screen.findByRole("figure", { name: "Diff" });
  expect(within(editDiff).getByText(line("- two"))).toBeInTheDocument();
  expect(within(editDiff).getByText(line("+ three"))).toBeInTheDocument();
  edit.unmount();

  const write = render(
    <ToolCard
      item={tool("Write", {
        title: "Write /fake/work/new.txt",
        kind: "edit",
        file_path: "/fake/work/new.txt",
        content: "fresh\nfile",
      })}
    />,
  );
  open();
  const writeDiff = await screen.findByRole("figure", { name: "Diff" });
  expect(within(writeDiff).getByText("+ fresh")).toBeInTheDocument();
  expect(within(writeDiff).getByText("+ file")).toBeInTheDocument();
  write.unmount();

  render(
    <ToolCard
      item={tool("MultiEdit", {
        title: "Edit /fake/work/one.txt",
        kind: "edit",
        file_path: "/fake/work/one.txt",
        edits: [
          { old_string: "a", new_string: "b" },
          { old_string: "", new_string: "c" },
        ],
      })}
    />,
  );
  open();
  await screen.findAllByRole("figure", { name: "Diff" });
  expect(screen.getByText(line("- a"))).toBeInTheDocument();
  expect(screen.getByText(line("+ b"))).toBeInTheDocument();
  expect(screen.getByText(line("+ c"))).toBeInTheDocument();
});
