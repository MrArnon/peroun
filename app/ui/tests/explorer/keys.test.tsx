import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  clearDirty,
  dir,
  file,
  findItem,
  item,
  mount,
  press,
  queryItem,
  resetMocks,
  select,
  selected,
  serve,
  tree,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
});

const expectSelected = (label: string) => waitFor(() => expect(selected()).toBe(item(label)));

const tabStops = () => {
  const root = tree();
  return [root, ...root.querySelectorAll<HTMLElement>("*")].filter(
    (el) => el.getAttribute("tabindex") === "0",
  );
};

test("tree_keys_follow_the_aria_pattern", async () => {
  serve({
    "": [dir("src"), file("README.md"), file("zeta.md")],
    src: [file("a.ts"), file("b.ts")],
  });
  const { props } = mount();
  await findItem("zeta.md");
  expect(tabStops()).toHaveLength(1);

  expect(item("src")).toHaveAttribute("aria-level", "1");
  expect(item("src")).toHaveAttribute("aria-setsize", "3");
  expect(item("src")).toHaveAttribute("aria-posinset", "1");
  expect(item("README.md")).toHaveAttribute("aria-posinset", "2");
  expect(item("zeta.md")).toHaveAttribute("aria-posinset", "3");
  expect(item("zeta.md")).toHaveAttribute("aria-setsize", "3");

  await select("src");
  press("ArrowDown");
  await expectSelected("README.md");
  press("ArrowUp");
  await expectSelected("src");

  press("ArrowRight");
  await waitFor(() => expect(item("src")).toHaveAttribute("aria-expanded", "true"));
  await findItem("b.ts");
  expect(selected()).toBe(item("src"));
  expect(item("a.ts")).toHaveAttribute("aria-level", "2");
  expect(item("a.ts")).toHaveAttribute("aria-setsize", "2");
  expect(item("a.ts")).toHaveAttribute("aria-posinset", "1");
  expect(item("b.ts")).toHaveAttribute("aria-posinset", "2");
  expect(tabStops()).toHaveLength(1);

  press("ArrowRight");
  await expectSelected("a.ts");
  press("ArrowDown");
  await expectSelected("b.ts");
  press("ArrowDown");
  await expectSelected("README.md");
  press("ArrowUp");
  await expectSelected("b.ts");
  press("ArrowLeft");
  await expectSelected("src");
  expect(item("src")).toHaveAttribute("aria-expanded", "true");

  press("End");
  await expectSelected("zeta.md");
  press("Home");
  await expectSelected("src");

  press("ArrowLeft");
  await waitFor(() => expect(item("src")).toHaveAttribute("aria-expanded", "false"));
  expect(queryItem("a.ts")).toBeNull();
  expect(selected()).toBe(item("src"));
  press("ArrowDown");
  await expectSelected("README.md");
  expect(tabStops()).toHaveLength(1);
  expect(props.openFile).not.toHaveBeenCalled();
});

test("type_ahead", async () => {
  serve({ "": [dir("src"), file("rabbit.txt"), file("README.md")] });
  mount();
  await select("src");
  press("r");
  await expectSelected("rabbit.txt");
  press("e");
  await expectSelected("README.md");
});
