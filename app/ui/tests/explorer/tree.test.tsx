import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { setDirty } from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import { markFor } from "../../src/explorer/marks";
import {
  clearDirty,
  deferred,
  dir,
  file,
  findItem,
  hasLetter,
  isDimmed,
  isStruck,
  item,
  labels,
  link,
  listCalls,
  listing,
  mount,
  nameOf,
  OTHER,
  openFolder,
  press,
  queryItem,
  ROOT,
  resetMocks,
  select,
  serve,
  serveStatus,
  settle,
  st,
  statusOf,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
});

const plain = { letter: null, ignored: false, changesInside: false };

const menuOptions = () =>
  ["menuitemradio", "menuitemcheckbox", "menuitem"].flatMap((role) => screen.queryAllByRole(role));

test("shows_the_folder_root", async () => {
  serve({ "": [dir("src"), file("README.md")] });
  mount();
  await findItem("README.md");
  expect(screen.getAllByRole("treeitem")).toHaveLength(2);
  expect(labels()).toEqual(["src", "README.md"]);
  expect(item("src")).toHaveAttribute("aria-expanded", "false");
  expect(item("README.md")).not.toHaveAttribute("aria-expanded");
  expect(editorApi.filesList).toHaveBeenCalledWith(ROOT, "");
  expect(screen.getAllByText(/\brepo\b/).length).toBeGreaterThan(0);
  expect(screen.getByRole("button", { name: "Refresh" })).toBeInTheDocument();
  cleanup();

  mount({ folder: null });
  expect(
    await screen.findByText("Open a session or a repository to see its files"),
  ).toBeInTheDocument();
  expect(screen.queryAllByRole("treeitem")).toHaveLength(0);
});

test("folder_menu_switches", async () => {
  serve({ "": [file("README.md")] });
  const { props } = mount();
  await findItem("README.md");
  const button = screen
    .getAllByRole("button")
    .find((b) => /^(menu|true)$/.test(b.getAttribute("aria-haspopup") ?? ""));
  expect(button).toBeDefined();
  fireEvent.click(button as HTMLElement);
  await screen.findByRole("menu");
  const shown = menuOptions().find((o) => /\brepo\b/.test(o.textContent ?? ""));
  const other = menuOptions().find((o) => o.textContent?.includes("second-tree"));
  expect(shown).toHaveAttribute("aria-checked", "true");
  expect(other).not.toHaveAttribute("aria-checked", "true");
  fireEvent.click(other as HTMLElement);
  expect(props.onFolder).toHaveBeenCalledWith(OTHER);
  expect(props.onFolder).toHaveBeenCalledTimes(1);
});

test("folders_load_when_opened", async () => {
  const children = deferred<ReturnType<typeof listing>>();
  serve({ "": [dir("src"), file("README.md")] });
  const base = vi.mocked(editorApi.filesList).getMockImplementation();
  vi.mocked(editorApi.filesList).mockImplementation((cwd, rel) =>
    rel === "src" ? children.promise : (base?.(cwd, rel) as ReturnType<typeof editorApi.filesList>),
  );
  mount();
  await select("src");
  press("ArrowRight");
  expect(await screen.findByText("Loading…")).toBeInTheDocument();
  children.resolve(listing([dir("inner"), file("a.ts")]));
  const child = await findItem("a.ts");
  expect(child).toHaveAttribute("aria-level", "2");
  expect(item("inner")).toHaveAttribute("aria-level", "2");
  expect(item("src")).toHaveAttribute("aria-level", "1");
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  expect(editorApi.filesList).toHaveBeenCalledWith(ROOT, "src");
  expect(listCalls("src")).toBe(1);

  await select("src");
  press("ArrowLeft");
  await waitFor(() => expect(item("src")).toHaveAttribute("aria-expanded", "false"));
  expect(queryItem("a.ts")).toBeNull();
  press("ArrowRight");
  await findItem("a.ts");
  expect(listCalls("src")).toBe(1);
});

test("errors_show_with_retry", async () => {
  serve({ "": [dir("src")], src: { error: "Fake: the folder could not be read" } });
  mount();
  await openFolder("src");
  expect(await screen.findByText("Fake: the folder could not be read")).toBeInTheDocument();
  const retry = screen.getByRole("button", { name: "Retry" });
  expect(listCalls("src")).toBe(1);
  serve({ "": [dir("src")], src: [file("a.ts")] });
  fireEvent.click(retry);
  await findItem("a.ts");
  expect(listCalls("src")).toBe(2);
  expect(screen.queryByText("Fake: the folder could not be read")).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Retry" })).not.toBeInTheDocument();
});

test("git_marks_and_ignored_dim", async () => {
  serve({
    "": [dir("dist"), dir("src"), file("b.ts"), file("c.ts"), file("README.md")],
    src: [file("a.ts")],
  });
  serveStatus([
    st("src/a.ts", { unstaged: "modified", staged: "added" }),
    st("b.ts", { untracked: true }),
    st("dist/", { ignored: true }),
    st("c.ts", { conflicted: true }),
  ]);
  mount();
  await waitFor(() => expect(hasLetter(item("b.ts"), "U")).toBe(true));
  expect(editorApi.gitStatus).toHaveBeenCalledWith(ROOT);
  expect(hasLetter(item("c.ts"), "!")).toBe(true);
  expect(isDimmed(item("dist"))).toBe(true);
  for (const letter of ["M", "A", "D", "R", "T", "U", "!"]) {
    expect(hasLetter(item("dist"), letter)).toBe(false);
    expect(hasLetter(item("README.md"), letter)).toBe(false);
  }
  expect(isDimmed(item("README.md"))).toBe(false);
  expect(isDimmed(item("b.ts"))).toBe(false);
  await openFolder("src");
  const a = await findItem("a.ts");
  expect(hasLetter(a, "M")).toBe(true);
  expect(hasLetter(a, "A")).toBe(false);
  expect(within(a).getByText("M")).toBeInTheDocument();

  const status = statusOf([
    st("src/a.ts", { unstaged: "modified" }),
    st("b.ts", { untracked: true }),
    st("dist/", { ignored: true }),
    st("c.ts", { conflicted: true }),
    st("both.ts", { staged: "added", unstaged: "modified" }),
    st("staged-only.ts", { staged: "renamed", oldPath: "was.ts" }),
    st("gone.ts", { staged: "deleted" }),
    st("kind.ts", { unstaged: "typeChanged" }),
    st("new.ts", { staged: "added" }),
  ]);
  expect(markFor("src/a.ts", false, status)).toEqual({ ...plain, letter: "M" });
  expect(markFor("b.ts", false, status)).toEqual({ ...plain, letter: "U" });
  expect(markFor("c.ts", false, status)).toEqual({ ...plain, letter: "!" });
  expect(markFor("dist", true, status)).toEqual({ ...plain, ignored: true });
  expect(markFor("dist/bundle.js", false, status)).toEqual({ ...plain, ignored: true });
  expect(markFor("dist/deep/inner", true, status)).toMatchObject({ letter: null, ignored: true });
  expect(markFor("README.md", false, status)).toEqual(plain);
  expect(markFor("both.ts", false, status).letter).toBe("M");
  expect(markFor("staged-only.ts", false, status).letter).toBe("R");
  expect(markFor("gone.ts", false, status).letter).toBe("D");
  expect(markFor("kind.ts", false, status).letter).toBe("T");
  expect(markFor("new.ts", false, status).letter).toBe("A");
});

test("changed_folders_get_a_dot", async () => {
  serve({ "": [dir("src"), dir("docs"), file("README.md")] });
  serveStatus([st("src/a.ts", { unstaged: "modified" })]);
  mount();
  await waitFor(() => expect(nameOf(item("src"))).toMatch(/changes inside/));
  expect(nameOf(item("docs"))).not.toMatch(/changes inside/);
  expect(nameOf(item("README.md"))).not.toMatch(/changes inside/);

  const status = statusOf([st("src/a.ts", { unstaged: "modified" })]);
  expect(markFor("src", true, status)).toEqual({ ...plain, changesInside: true });
  const deep = statusOf([st("lib/x/y/z.ts", { untracked: true })]);
  expect(markFor("lib", true, deep).changesInside).toBe(true);
  expect(markFor("lib/x", true, deep).changesInside).toBe(true);
  expect(markFor("lib/q", true, deep).changesInside).toBe(false);
  expect(markFor("li", true, deep).changesInside).toBe(false);
  expect(markFor("out", true, statusOf([st("out/", { ignored: true })])).changesInside).toBe(false);
});

test("deleted_files_still_show", async () => {
  serve({ "": [file("keep.ts")] });
  serveStatus([st("old.ts", { staged: "deleted" })]);
  mount();
  const old = await findItem("old.ts");
  expect(isDimmed(old)).toBe(true);
  expect(isStruck(old)).toBe(true);
  expect(hasLetter(old, "D")).toBe(true);
  expect(isStruck(item("keep.ts"))).toBe(false);
  expect(screen.getAllByRole("treeitem")).toHaveLength(2);
});

test("not_saved_marks", async () => {
  serve({ "": [dir("src"), file("README.md")], src: [file("a.ts"), file("b.ts")] });
  mount();
  await openFolder("src");
  await findItem("a.ts");
  expect(nameOf(item("a.ts"))).not.toMatch(/not saved/);
  act(() => setDirty(`${ROOT}/src/a.ts`, true));
  await waitFor(() => expect(nameOf(item("a.ts"))).toMatch(/not saved/));
  expect(nameOf(item("b.ts"))).not.toMatch(/not saved/);
  expect(nameOf(item("README.md"))).not.toMatch(/not saved/);
  act(() => setDirty(`${ROOT}/src/a.ts`, false));
  await waitFor(() => expect(nameOf(item("a.ts"))).not.toMatch(/not saved/));
});

test("links_outside_do_not_open", async () => {
  serve({ "": [link("elsewhere", false), file("README.md")] });
  const { props } = mount();
  const away = await findItem("elsewhere");
  expect(isDimmed(away)).toBe(true);
  expect(away).not.toHaveAttribute("aria-expanded");
  await select("elsewhere");
  press("Enter");
  press("ArrowRight");
  fireEvent.doubleClick(item("elsewhere"));
  await settle();
  expect(props.openFile).not.toHaveBeenCalled();
  expect(listCalls("elsewhere")).toBe(0);
  expect(item("elsewhere")).not.toHaveAttribute("aria-expanded");
  expect(isDimmed(item("README.md"))).toBe(false);
});

test("bounds_notes", async () => {
  const many = Array.from({ length: 10_000 }, (_, i) => file(`f${String(i).padStart(5, "0")}.txt`));
  serve({ "": listing(many, { total: 12_000, unreadable: 2 }) });
  mount();
  expect(await screen.findByText("10,000 of 12,000 shown")).toBeInTheDocument();
  expect(screen.getByText("2 names could not be shown")).toBeInTheDocument();
  cleanup();

  serve({ "": listing([file("a.ts")], { total: 1, unreadable: 0 }) });
  mount();
  await findItem("a.ts");
  expect(screen.queryByText(/ shown$/)).not.toBeInTheDocument();
  expect(screen.queryByText(/could not be shown/)).not.toBeInTheDocument();
  // Ten thousand rows take over 30 s under coverage on the hosted macOS runners.
}, 90_000);

test("names_are_inert", async () => {
  serve({ "": [file("\u202E<img src=x>")] });
  const { container } = mount();
  await waitFor(() => expect(container.textContent).toContain("<U+202E><img src=x>"));
  expect(container.querySelector("img")).toBeNull();
  expect(container.textContent).not.toContain("\u202E");
  expect(screen.getAllByRole("treeitem")).toHaveLength(1);
});
