import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { BranchList } from "../../src/api";
import * as scm from "../../src/changes/scmApi";
import {
  BRANCHES,
  branchButton,
  deferred,
  mountReady,
  openBranchMenu,
  queryItem,
  resetAll,
} from "../p10-scm/support";

vi.mock("../../src/api");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/changes/scmApi");
vi.mock("../../src/workspace/repoSignal", { spy: true });

beforeEach(() => resetAll());

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const MENU_CHILD = /^(menuitem|menuitemradio|menuitemcheckbox|group|separator)$/;

test("a_reopened_branch_menu_never_shows_the_last_answer", async () => {
  await mountReady();
  await openBranchMenu("main");
  expect(queryItem(/fake-beta/)).not.toBeNull();
  fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());

  const later = deferred<BranchList>();
  vi.mocked(scm.gitBranches).mockReturnValue(later.promise);
  fireEvent.click(branchButton("main"));
  await screen.findByRole("menu", { name: "Branches" });
  expect(queryItem(/fake-beta/)).toBeNull();
  await act(async () => later.resolve(BRANCHES));
  expect(queryItem(/fake-beta/)).not.toBeNull();
});

test("the_branch_menus_hold_only_items_and_groups", async () => {
  await mountReady();
  await openBranchMenu("main");
  fireEvent.click(queryItem("Create branch…") as HTMLElement);
  await screen.findByRole("textbox", { name: "New branch name" });
  const menus = screen.getAllByRole("menu");
  expect(menus.length).toBeGreaterThan(0);
  for (const menu of menus) {
    expect(menu.querySelector("input, fieldset, legend")).toBeNull();
    for (const child of menu.children) {
      const role = child.getAttribute("role") ?? "";
      expect(role).toMatch(MENU_CHILD);
      if (role === "group")
        for (const inner of child.children)
          expect(
            inner.getAttribute("aria-hidden") === "true" ||
              /^menuitem/.test(inner.getAttribute("role") ?? ""),
          ).toBe(true);
    }
  }
  expect(screen.getByRole("dialog")).toContainElement(
    screen.getByRole("textbox", { name: "Filter branches" }),
  );
});
