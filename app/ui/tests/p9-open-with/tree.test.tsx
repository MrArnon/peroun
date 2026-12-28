import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { canOpenWith, openWithChoices } from "../../src/ui/openWith";
import * as viewerApi from "../../src/viewer/viewerApi";
import { dir, file, findItem, mount, ROOT, resetMocks, serve, settle } from "../explorer/helpers";
import {
  CANCELLED,
  callOrder,
  choiceNames,
  OPEN_WITH,
  OPENED,
  onPlatform,
  openMenu,
  type Platform,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

const README = `${ROOT}/README.md`;
const pick = () => vi.mocked(api.openWithPick);

beforeEach(() => {
  resetMocks();
  serve({ "": [dir("src"), file("README.md")], src: [file("a.ts")] });
  vi.mocked(api.viewerOpen).mockImplementation((path: string) =>
    Promise.resolve({
      id: "v-fake-7",
      path,
      name: path.slice(path.lastIndexOf("/") + 1),
      kind: "markdown",
      bytes: 12,
      modifiedMs: 1000,
      mediaType: null,
      language: null,
      tooLarge: false,
      repo: null,
      relative: null,
      quickLook: false,
    }),
  );
  pick().mockResolvedValue(OPENED);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const treeMenu = async () => {
  fireEvent.contextMenu(await findItem("README.md"));
  return openMenu();
};

test.each<Platform>(["mac", "windows"])("tree_and_header_offer_open_with (tree, %s)", async (p) => {
  onPlatform(p);
  expect(canOpenWith()).toBe(true);
  expect(openWithChoices(() => Promise.resolve("v-fake-7"))).toHaveLength(1);
  mount();
  const menu = await treeMenu();
  const names = choiceNames(menu);
  expect(names).toContain(OPEN_WITH);
  expect(names.indexOf(OPEN_WITH)).toBe(names.indexOf("Open in default app") + 1);

  fireEvent.click(within(menu).getByRole("menuitem", { name: OPEN_WITH }));
  await waitFor(() => expect(pick()).toHaveBeenCalledWith("v-fake-7"));
  expect(pick()).toHaveBeenCalledTimes(1);
  expect(api.viewerOpen).toHaveBeenCalledWith(README);
  expect(callOrder(api.viewerOpen)).toBeLessThan(callOrder(api.openWithPick));
  await waitFor(() => expect(api.viewerClose).toHaveBeenCalledWith("v-fake-7"));
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  expect(api.viewerOpenDefault).not.toHaveBeenCalled();
  expect(viewerApi.viewerReveal).not.toHaveBeenCalled();
});

test("open_with_hidden_where_unsupported (tree)", async () => {
  onPlatform("linux");
  expect(canOpenWith()).toBe(false);
  expect(openWithChoices(() => Promise.resolve("v-fake-7"))).toEqual([]);
  mount();
  const names = choiceNames(await treeMenu());
  expect(names).toContain("Open in default app");
  expect(names).not.toContain(OPEN_WITH);
  expect(names.filter((n) => /open with/i.test(n))).toEqual([]);
});

test("cancelled_pick_opens_nothing (tree)", async () => {
  onPlatform("mac");
  pick().mockResolvedValue(CANCELLED);
  mount();
  await findItem("README.md");
  await settle();
  const before = document.body.textContent;

  const menu = await treeMenu();
  fireEvent.click(within(menu).getByRole("menuitem", { name: OPEN_WITH }));
  await waitFor(() => expect(pick()).toHaveBeenCalledWith("v-fake-7"));
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  await waitFor(() => expect(api.viewerClose).toHaveBeenCalledWith("v-fake-7"));
  await settle();
  await new Promise((r) => setTimeout(r, 50));
  await settle();

  expect(document.body.textContent).toBe(before);
  expect(api.viewerOpenDefault).not.toHaveBeenCalled();
  expect(viewerApi.viewerReveal).not.toHaveBeenCalled();
});
