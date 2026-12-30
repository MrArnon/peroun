import "@testing-library/jest-dom/vitest";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { groupSessions, NO_FOLDER } from "../../src/grouping";
import { SessionSidebar } from "../../src/SessionSidebar";
import { setSessionMarks } from "../../src/workspace/sessionMeta";
import { mocks } from "../workspace/helpers";
import {
  clearMarks,
  EXPANDED_KEY,
  expandOtherFolders,
  group,
  groupHeadings,
  NO_FOLDER_KEY,
  OTHER_FOLDERS,
  OTHER_TITLES,
  option,
  precedes,
  queryOption,
  ROWS,
  row,
  STATES,
} from "./fixtures";

const folders = vi.hoisted(() => ({ sessionFoldersState: vi.fn() }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/workspace/sessionFoldersApi", () => folders);

type States = NonNullable<Parameters<typeof groupSessions>[2]>;
const stateMap = (record: Record<string, string>) => new Map(Object.entries(record)) as States;

const renderSidebar = async (first = "Alpha work") => {
  const view = render(<SessionSidebar />);
  await screen.findByRole("option", { name: new RegExp(first) });
  return view;
};

beforeEach(() => {
  localStorage.clear();
  clearMarks();
  mocks.listSessions.mockResolvedValue(ROWS);
  mocks.searchSessions.mockResolvedValue([]);
  folders.sessionFoldersState.mockReset();
  folders.sessionFoldersState.mockResolvedValue(STATES);
});

afterEach(() => {
  cleanup();
  clearMarks();
  localStorage.clear();
});

test("groups_use_the_folder_the_session_started_in", async () => {
  const rows = [
    row("a1", "Alpha work", "/work/alpha/web", "/work/alpha", 900),
    row("b1", "Beta work", "/work/beta", undefined, 300),
    row("a2", "Alpha older", "/work/alpha", "/work/alpha", 100),
  ];
  const states = stateMap({ "/work/alpha": "known", "/work/beta": "known" });
  expect(groupSessions(rows, undefined, states).map((g) => g.label)).toEqual(["alpha", "beta"]);
  expect(groupSessions(rows).map((g) => g.label)).toEqual(["alpha", "beta"]);

  mocks.listSessions.mockResolvedValue(rows);
  await renderSidebar();
  await waitFor(() => expect(folders.sessionFoldersState).toHaveBeenCalled());
  const alpha = within(group("alpha"));
  expect(alpha.getByRole("option", { name: /Alpha work/ })).toBeInTheDocument();
  expect(alpha.getByRole("option", { name: /Alpha older/ })).toBeInTheDocument();
  expect(within(group("beta")).getByRole("option", { name: /Beta work/ })).toBeInTheDocument();
  expect(screen.queryByRole("group", { name: "web" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "web" })).not.toBeInTheDocument();
  expect(groupHeadings()).toEqual(["alpha", "beta"]);
  expect(folders.sessionFoldersState).toHaveBeenCalledTimes(1);
});

test("other_folders_group_collects_the_rest", async () => {
  let answer: (states: typeof STATES) => void = () => {};
  folders.sessionFoldersState.mockReturnValue(
    new Promise((resolve) => {
      answer = resolve;
    }),
  );
  await renderSidebar();
  expect(screen.getByRole("group", { name: "fake-scratch" })).toBeInTheDocument();

  answer(STATES);
  expect(await screen.findByRole("button", { name: OTHER_FOLDERS })).toBeInTheDocument();
  await expandOtherFolders();

  const others = group(OTHER_FOLDERS);
  const shown = within(others)
    .getAllByRole("option")
    .map((el) => OTHER_TITLES.find((t) => el.textContent?.includes(t)));
  expect(shown).toEqual(OTHER_TITLES);
  for (const name of ["fake-scratch", "old-web", "web", "deeper"]) {
    expect(screen.queryByRole("group", { name })).not.toBeInTheDocument();
  }
  expect(within(group("alpha")).queryByRole("option", { name: /Scratch run/ })).toBeNull();
  expect(within(group("beta")).queryByRole("option", { name: /Elsewhere run/ })).toBeNull();

  const folderOf: [string, string, string][] = [
    ["Scratch run", "fake-scratch", "/tmp/fake-scratch"],
    ["Old gone run", "old-web", "/fake-gone/old-web"],
    ["Elsewhere run", "web", "/fake-elsewhere/web"],
  ];
  for (const [title, last, full] of folderOf) {
    const el = within(others).getByRole("option", { name: new RegExp(title) });
    expect(el).toHaveTextContent(last);
    const tips = [el, ...el.querySelectorAll("[title]")].map((n) => n.getAttribute("title"));
    expect(tips).toContain(full);
  }
});

test("other_folders_sit_below_and_start_collapsed", async () => {
  const first = await renderSidebar();
  const toggle = await screen.findByRole("button", { name: OTHER_FOLDERS });
  expect(groupHeadings()).toEqual(["alpha", "beta", OTHER_FOLDERS]);
  expect(precedes(group("beta"), group(OTHER_FOLDERS))).toBe(true);
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(screen.getByRole("button", { name: "alpha" })).toHaveAttribute("aria-expanded", "true");
  for (const title of OTHER_TITLES) expect(queryOption(title)).not.toBeInTheDocument();

  await expandOtherFolders();
  for (const title of OTHER_TITLES) expect(option(title)).toBeInTheDocument();
  expect(JSON.parse(localStorage.getItem(EXPANDED_KEY) ?? "[]")).toContain(NO_FOLDER_KEY);

  first.unmount();
  await renderSidebar();
  expect(await screen.findByRole("option", { name: /Scratch run/ })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: OTHER_FOLDERS })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
});

test("old_no_folder_prefs_still_match", async () => {
  expect(NO_FOLDER).toBe(NO_FOLDER_KEY);
  const groups = groupSessions(ROWS, undefined, stateMap(STATES));
  const last = groups.at(-1);
  expect(last?.key).toBe(NO_FOLDER_KEY);
  expect(last?.label).toBe(OTHER_FOLDERS);
  expect(groups.filter((g) => g.key === NO_FOLDER_KEY)).toHaveLength(1);
  for (const label of ["fake-scratch", "old-web", "web"]) {
    expect(groups.map((g) => g.label)).not.toContain(label);
  }

  localStorage.setItem(EXPANDED_KEY, JSON.stringify([NO_FOLDER_KEY]));
  await renderSidebar();
  expect(await screen.findByRole("option", { name: /Scratch run/ })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: OTHER_FOLDERS })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  expect(screen.queryByRole("heading", { name: NO_FOLDER_KEY })).not.toBeInTheDocument();
});

test("pinned_sessions_stay_pinned", async () => {
  setSessionMarks("t1", { pinned: true });
  const groups = groupSessions(ROWS, new Set(["t1"]), stateMap(STATES));
  expect(groups[0]?.label).toBe("Pinned");
  expect(groups.at(-1)?.key).toBe(NO_FOLDER_KEY);

  await renderSidebar();
  const pinned = await screen.findByRole("group", { name: "Pinned" });
  expect(within(pinned).getByRole("option", { name: /Scratch run/ })).toBeInTheDocument();
  await expandOtherFolders();
  const others = within(group(OTHER_FOLDERS));
  expect(others.queryByRole("option", { name: /Scratch run/ })).not.toBeInTheDocument();
  expect(others.getByRole("option", { name: /Old gone run/ })).toBeInTheDocument();
  expect(screen.getAllByRole("option", { name: /Scratch run/ })).toHaveLength(1);
  expect(precedes(pinned, group("alpha"))).toBe(true);
});
