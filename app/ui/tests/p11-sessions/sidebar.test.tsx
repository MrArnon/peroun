import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SessionSidebar } from "../../src/SessionSidebar";
import * as otherFolders from "../../src/workspace/otherFolders";
import {
  clearMarks,
  expandOtherFolders,
  HIDDEN_MAX,
  HIDDEN_SESSIONS_KEY,
  hideAll,
  hideRow,
  OTHER_FOLDERS,
  OTHER_TITLES,
  option,
  precedes,
  queryOption,
  ROWS,
  STATES,
  showHiddenButton,
  storedIds,
} from "../p10-sessions/fixtures";
import { mocks } from "../workspace/helpers";
import {
  countWrites,
  fillers,
  KEPT_KEY,
  keptCleared,
  keptIds,
  line,
  queryLine,
  SHOW_ALL,
  store,
} from "./fixtures";

const seen = vi.hoisted(() => ({ sessionFoldersState: vi.fn() }));

vi.mock("../../src/api", async () => {
  const helpers = await import("../workspace/helpers");
  helpers.createApiMock();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => helpers.mocks[name]?.(...args);
      },
      has: (_t, name: string) => name in helpers.mocks,
    },
  );
});
vi.mock("../../src/workspace/sessionFoldersApi", () => ({
  sessionFoldersState: (...args: unknown[]) => seen.sessionFoldersState(...args),
}));
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  invoke: () => new Promise(() => {}),
}));

const OTHER_IDS = ["t1", "g1", "n1", "e1"];

const renderSidebar = async () => {
  const view = render(<SessionSidebar />);
  await screen.findByRole("option", { name: /Alpha work/ });
  return view;
};

const toggle = () => screen.getByRole("button", { name: OTHER_FOLDERS });

const focusOnHeading = () => {
  const button = toggle();
  const heading = button.closest("h1, h2, h3, h4, h5, h6, [role='heading']");
  const active = document.activeElement;
  return active === button || (heading !== null && active === heading);
};

beforeEach(() => {
  localStorage.clear();
  clearMarks();
  mocks.listSessions.mockResolvedValue(ROWS);
  mocks.searchSessions.mockResolvedValue([]);
  seen.sessionFoldersState.mockReset();
  seen.sessionFoldersState.mockResolvedValue(STATES);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMarks();
  localStorage.clear();
});

test("hide_all_keeps_the_group_s_ids", async () => {
  expect(otherFolders.HIDDEN_OTHER_FOLDERS_KEY).toBe(KEPT_KEY);
  store(KEPT_KEY, ["fake-kept-earlier"]);
  store(HIDDEN_SESSIONS_KEY, ["fake-kept-earlier"]);
  await renderSidebar();
  await hideRow("Alpha older");
  await waitFor(() => expect(storedIds()).toContain("a2"));
  await screen.findByRole("button", { name: OTHER_FOLDERS });
  await expandOtherFolders();

  await hideAll();

  await waitFor(() =>
    expect(new Set(keptIds())).toEqual(new Set(["fake-kept-earlier", ...OTHER_IDS])),
  );
  expect(keptIds()).toHaveLength(5);
  expect(keptIds()).not.toContain("a2");
  for (const id of [...OTHER_IDS, "a2", "fake-kept-earlier"]) expect(storedIds()).toContain(id);
  for (const title of OTHER_TITLES) expect(queryOption(title)).not.toBeInTheDocument();
  expect(option("Alpha work")).toBeInTheDocument();
});

test("kept_ids_are_capped", async () => {
  expect(HIDDEN_MAX).toBe(5_000);
  const earlier = fillers(HIDDEN_MAX - 1);
  store(KEPT_KEY, earlier);
  store(HIDDEN_SESSIONS_KEY, earlier);
  mocks.listSessions.mockResolvedValue(ROWS.filter((r) => !["n1", "e1"].includes(r.id)));
  await renderSidebar();
  await screen.findByRole("button", { name: OTHER_FOLDERS });

  await hideAll();

  await waitFor(() => expect(keptIds()).toContain("g1"));
  const kept = keptIds();
  expect(kept).toHaveLength(HIDDEN_MAX);
  expect(kept).toContain("t1");
  expect(kept).toContain("g1");
  expect(kept).not.toContain("fake-kept-0000");
  expect(kept).toContain("fake-kept-0001");
  expect(kept).toContain(`fake-kept-${String(HIDDEN_MAX - 2).padStart(4, "0")}`);
});

test("show_all_brings_the_group_back", async () => {
  store(KEPT_KEY, ["fake-kept-gone"]);
  store(HIDDEN_SESSIONS_KEY, ["fake-kept-gone"]);
  await renderSidebar();
  await hideRow("Alpha older");
  await screen.findByRole("button", { name: OTHER_FOLDERS });
  await expandOtherFolders();
  await hideAll();
  await waitFor(() => {
    for (const id of OTHER_IDS) expect(storedIds()).toContain(id);
  });

  const showAll = await screen.findByRole("button", { name: SHOW_ALL });
  const more = showHiddenButton();
  expect(more).toBeInTheDocument();
  expect(precedes(showAll, more as HTMLElement)).toBe(true);

  const writes = countWrites();
  fireEvent.click(showAll);

  await waitFor(() => expect(focusOnHeading()).toBe(true));
  writes.restore();
  expect(toggle()).toHaveAttribute("aria-expanded", "false");
  expect(writes.of(HIDDEN_SESSIONS_KEY)).toBe(1);
  expect(writes.of(KEPT_KEY)).toBe(1);
  expect(storedIds()).toEqual(["a2"]);
  expect(keptCleared()).toBe(true);
  expect(screen.queryByRole("button", { name: SHOW_ALL })).not.toBeInTheDocument();
  expect(queryLine("Other folders:")).toBeNull();
  expect(await screen.findByRole("button", { name: "Show hidden sessions (1)" })).toBeVisible();

  await expandOtherFolders();
  for (const title of OTHER_TITLES) expect(option(title)).toBeInTheDocument();
  expect(queryOption("Alpha older")).not.toBeInTheDocument();
  expect(option("Alpha work")).toBeInTheDocument();
});

test("show_all_counts_the_group_s_hidden", async () => {
  await renderSidebar();
  await screen.findByRole("button", { name: OTHER_FOLDERS });
  expect(screen.queryByRole("button", { name: SHOW_ALL })).not.toBeInTheDocument();
  expect(queryLine("Other folders:")).toBeNull();

  await hideRow("Alpha older");
  await screen.findByRole("button", { name: "Show hidden sessions (1)" });
  expect(screen.queryByRole("button", { name: SHOW_ALL })).not.toBeInTheDocument();
  expect(queryLine("Other folders:")).toBeNull();

  await expandOtherFolders();
  await hideRow("Scratch run");
  const more = await screen.findByRole("button", { name: "Show hidden sessions (2)" });
  await waitFor(() => line("Other folders: 1 hidden"));
  expect(precedes(line("Other folders: 1 hidden"), more)).toBe(true);
  expect(screen.getByRole("button", { name: SHOW_ALL })).toBeInTheDocument();

  await hideAll();
  const all = await screen.findByRole("button", { name: "Show hidden sessions (5)" });
  await waitFor(() => line("Other folders: 4 hidden"));
  expect(precedes(line("Other folders: 4 hidden"), all)).toBe(true);
  expect(keptIds()).not.toContain("a2");

  fireEvent.click(screen.getByRole("button", { name: SHOW_ALL }));
  await waitFor(() => expect(storedIds()).toEqual(["a2"]));
  expect(await screen.findByRole("button", { name: "Show hidden sessions (1)" })).toBeVisible();
  expect(queryLine("Other folders:")).toBeNull();
});
