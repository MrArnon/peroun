import { cleanup, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { clearDirty, dir, file, findItem, item, resetMocks } from "../explorer/helpers";
import { dragLabel, installPointer, removePointer } from "../p9-tree-drag/pointer";
import { dragTo } from "../p9-tree-drag/scene";
import { disk, mountTree, onPlatform } from "./support";

vi.hoisted(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Linux x86_64");
});

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => {
  onPlatform("linux");
  resetMocks();
});

afterEach(() => {
  cleanup();
  clearDirty();
  removePointer();
});

const TRICK = "abc\u202edef";

test("a_hidden_character_in_the_target_shows_as_a_mark", async () => {
  disk({ "": [dir(TRICK), file("README.md")], [TRICK]: [] });
  mountTree();
  await findItem("README.md");
  const target = within(item("README.md").parentElement as HTMLElement)
    .getAllByRole("treeitem")
    .find((el) => el.textContent?.includes("abc")) as HTMLElement;
  const readme = within(item("README.md")).getAllByText("README.md")[0];
  installPointer((x) => (x < 100 ? readme : x < 200 ? target : document.body));

  await dragTo(readme, { x: 150, y: 50 });
  const text = dragLabel("README.md")?.textContent ?? "";
  expect(text).toContain("Move to abc<U+202E>def");
  expect(text).not.toContain("\u202e");
});
