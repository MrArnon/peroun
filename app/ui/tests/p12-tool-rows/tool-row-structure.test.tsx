import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { LinkRoot } from "../../src/chat/FileLink";
import { ToolCard } from "../../src/chat/ToolCard";
import { ToolGroup } from "../../src/chat/ToolGroup";

vi.mock("../../src/api", () => ({
  resolvePath: vi.fn(),
  openPath: vi.fn(),
  revealPath: vi.fn(),
}));

afterEach(cleanup);

const CWD = "/fake/rows";
const tool = (id: string, name: string, input: unknown) => ({
  kind: "tool" as const,
  toolUseId: id,
  name,
  input,
  result: { text: "fake output", isError: false },
});

const show = (item: ReturnType<typeof tool>) => {
  vi.mocked(api.resolvePath).mockImplementation((cwd, path) =>
    Promise.resolve(path.startsWith("/") ? path : `${cwd}/${path}`),
  );
  return render(
    <LinkRoot.Provider value={CWD}>
      <ToolCard item={item} />
    </LinkRoot.Provider>,
  ).container;
};

const kinds = (el: Element) =>
  [...el.children].map((c) => (c.tagName === "svg" ? "icon" : c.className));

test("a_linked_row_puts_the_link_after_the_name_in_the_row", async () => {
  const box = show(tool("r1", "Read", { file_path: `${CWD}/src/a-fake-file.ts` }));
  await waitFor(() => expect(box.querySelector(".file-link")).not.toBeNull());
  const row = box.querySelector(".tool-row") as HTMLElement;
  expect(kinds(row)).toEqual(["tool-toggle", "tool-summary", "tool-status tool-done"]);
  expect(kinds(row.querySelector(".tool-toggle") as Element)).toEqual([
    "icon",
    "icon",
    "tool-name",
  ]);
  expect(row.children[1].querySelector(".file-link")?.textContent).toBe(
    `${CWD}/src/a-fake-file.ts`,
  );
});

test("an_unlinked_row_keeps_the_same_order", () => {
  const box = show(tool("b1", "Bash", { command: "echo fake" }));
  const toggle = box.querySelector(".tool-row > .tool-toggle") as Element;
  expect(kinds(toggle)).toEqual(["icon", "icon", "tool-name", "tool-summary"]);
});

test("counts_follow_the_link", async () => {
  const box = show(
    tool("w1", "Write", { file_path: `${CWD}/b-fake-file.txt`, content: "one\ntwo\nthree" }),
  );
  await waitFor(() => expect(box.querySelector(".file-link")).not.toBeNull());
  expect(kinds(box.querySelector(".tool-row") as Element)).toEqual([
    "tool-toggle",
    "tool-summary",
    "tool-summary tool-counts",
    "tool-status tool-done",
  ]);
});

test("a_name_has_its_full_text_as_its_tooltip", () => {
  const long = "fake_server_with_a_long_name__fetch_every_record";
  const box = show(tool("n1", long, { query: "fake" }));
  expect(box.querySelector(".tool-name")).toHaveAttribute("title", long);
});

test("a_group_label_truncates_as_a_name", () => {
  const box = render(
    <ToolGroup
      items={[
        tool("g1", "Read", { file_path: "/fake/one.ts" }),
        tool("g2", "Read", { file_path: "/fake/two.ts" }),
      ]}
    />,
  ).container;
  expect(box.querySelector(".tool-row > .tool-toggle > .tool-name")?.textContent).toBe(
    "Read 2 files",
  );
});
