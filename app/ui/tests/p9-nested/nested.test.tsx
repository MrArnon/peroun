import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { FolderEntry, StatusList } from "../../src/api";
import { markFor } from "../../src/explorer/marks";
import { NESTED_REPOS_MAX } from "../../src/releaseLimits";
import {
  clearDirty,
  findItem,
  hasLetter,
  item,
  mount,
  openFolder,
  ROOT,
  resetMocks,
  serve,
  settle,
  st,
  statusOf,
} from "../explorer/helpers";
import {
  CAPPED_TEXT,
  hasBranchIcon,
  nestedPath,
  nestedStatusCalls,
  plainDir,
  plainFile,
  repoDir,
  says,
  serveStatuses,
  statusCallsFor,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
});

const LETTERS = ["M", "A", "D", "R", "T", "U", "!"];
const noLetter = (el: HTMLElement) => LETTERS.every((letter) => !hasLetter(el, letter));
const notAsked = () => new Map();

test("nested_repositories_take_no_outer_marks", async () => {
  serve({
    "": [repoDir("inner"), plainDir("src"), plainFile("top.ts")],
    inner: [plainDir("lib"), plainFile("a.ts")],
    "inner/lib": [plainFile("b.ts")],
    src: [plainFile("c.ts")],
  });
  const outer = statusOf([st("inner/", { untracked: true }), st("top.ts", { untracked: true })]);
  serveStatuses({ [ROOT]: outer, [nestedPath("inner")]: statusOf([]) });
  mount();
  await waitFor(() => expect(hasLetter(item("top.ts"), "U")).toBe(true));

  const inner = item("inner");
  expect(hasLetter(inner, "U")).toBe(false);
  expect(inner).toHaveAccessibleDescription(/Repository/);
  expect(hasBranchIcon(inner)).toBe(true);
  expect(item("src")).not.toHaveAccessibleDescription(/Repository/);
  expect(hasBranchIcon(item("src"))).toBe(false);

  await openFolder("inner");
  await findItem("a.ts");
  await settle();
  expect(hasLetter(item("a.ts"), "U")).toBe(false);
  expect(hasLetter(item("lib"), "U")).toBe(false);
  await openFolder("lib");
  await findItem("b.ts");
  await settle();
  expect(hasLetter(item("b.ts"), "U")).toBe(false);
  expect(hasLetter(item("inner"), "U")).toBe(false);

  const nested = { roots: new Set(["inner"]), status: notAsked() };
  expect(markFor("inner", true, outer, nested).letter).toBeNull();
  expect(markFor("inner/a.ts", false, outer, nested).letter).toBeNull();
  expect(markFor("inner/lib", true, outer, nested).letter).toBeNull();
  expect(markFor("inner/lib/b.ts", false, outer, nested).letter).toBeNull();
  expect(markFor("top.ts", false, outer, nested).letter).toBe("U");
});

test("expanding_a_nested_repository_asks_its_status", async () => {
  serve({
    "": [repoDir("inner"), plainFile("top.ts")],
    inner: [plainFile("a.ts"), plainFile("same.ts")],
  });
  const outer = statusOf([st("inner/", { untracked: true })]);
  const own = statusOf([st("a.ts", { unstaged: "modified" })]);
  serveStatuses({ [ROOT]: outer, [nestedPath("inner")]: own });
  mount();
  await findItem("inner");
  await waitFor(() => expect(statusCallsFor(ROOT)).toBeGreaterThan(0));
  await settle();
  expect(nestedStatusCalls()).toBe(0);

  await openFolder("inner");
  await waitFor(() => expect(hasLetter(item("a.ts"), "M")).toBe(true));
  await settle();
  expect(statusCallsFor(nestedPath("inner"))).toBe(1);
  expect(nestedStatusCalls()).toBe(1);
  expect(noLetter(item("same.ts"))).toBe(true);
  expect(hasLetter(item("a.ts"), "U")).toBe(false);

  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() => expect(statusCallsFor(nestedPath("inner"))).toBe(2));
  await settle();
  expect(statusCallsFor(nestedPath("inner"))).toBe(2);
  await waitFor(() => expect(hasLetter(item("a.ts"), "M")).toBe(true));

  const nested = { roots: new Set(["inner"]), status: new Map([["inner", own]]) };
  expect(markFor("inner/a.ts", false, outer, nested).letter).toBe("M");
  expect(markFor("inner/same.ts", false, outer, nested).letter).toBeNull();
});

const COUNT = 17;
const two = (n: number) => String(n).padStart(2, "0");
const repoName = (n: number) => `repo${two(n)}`;
const fileName = (n: number) => `f${two(n)}.ts`;

async function manyRepositories() {
  const levels: Record<string, FolderEntry[]> = { "": [] };
  const statuses: Record<string, StatusList> = {};
  for (let n = 1; n <= COUNT; n += 1) {
    levels[""].push(repoDir(repoName(n)));
    levels[repoName(n)] = [plainFile(fileName(n))];
    statuses[nestedPath(repoName(n))] = statusOf([st(fileName(n), { unstaged: "modified" })]);
  }
  const outer = statusOf([st(`${repoName(COUNT)}/`, { untracked: true })]);
  statuses[ROOT] = outer;
  serve(levels);
  serveStatuses(statuses);
  mount();
  await findItem(repoName(COUNT));
  for (let n = 1; n <= COUNT; n += 1) {
    await openFolder(repoName(n));
    await findItem(fileName(n));
    if (n < COUNT) await waitFor(() => expect(hasLetter(item(fileName(n)), "M")).toBe(true));
  }
  await settle();
  return outer;
}

test("nested_status_is_capped", async () => {
  expect(NESTED_REPOS_MAX).toBe(16);
  await manyRepositories();
  for (let n = 1; n < COUNT; n += 1) {
    expect(statusCallsFor(nestedPath(repoName(n))), repoName(n)).toBe(1);
    expect(says(item(repoName(n)), CAPPED_TEXT), repoName(n)).toBe(false);
  }
  expect(statusCallsFor(nestedPath(repoName(COUNT)))).toBe(0);
  expect(nestedStatusCalls()).toBe(NESTED_REPOS_MAX);
  expect(says(item(repoName(COUNT)), CAPPED_TEXT)).toBe(true);
});

test("a_capped_repository_says_so", async () => {
  const outer = await manyRepositories();
  const capped = item(repoName(COUNT));
  expect(says(capped, CAPPED_TEXT)).toBe(true);
  expect(noLetter(capped)).toBe(true);
  expect(noLetter(item(fileName(COUNT)))).toBe(true);
  expect(hasLetter(item(fileName(1)), "M")).toBe(true);

  const roots = new Set(Array.from({ length: COUNT }, (_, i) => repoName(i + 1)));
  const nested = { roots, status: new Map([[repoName(COUNT), "capped" as const]]) };
  const rel = `${repoName(COUNT)}/${fileName(COUNT)}`;
  expect(markFor(rel, false, outer, nested)).toMatchObject({ letter: null, changesInside: false });
  expect(markFor(repoName(COUNT), true, outer, nested).letter).toBeNull();
});
