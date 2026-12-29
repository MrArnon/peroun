import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SessionSidebar } from "../../src/SessionSidebar";
import { sessionMarks } from "../../src/workspace/sessionMeta";
import { mocks } from "../workspace/helpers";
import {
  clearMarks,
  expandOtherFolders,
  group,
  HIDDEN_MAX,
  HIDDEN_SESSIONS_KEY,
  hideAll,
  hideRow,
  IDS,
  OTHER_FOLDERS,
  OTHER_TITLES,
  option,
  precedes,
  queryOption,
  ROWS,
  STATES,
  showHiddenButton,
  showInList,
  storedIds,
} from "./fixtures";

const seen = vi.hoisted(() => ({
  calls: [] as string[],
  invokes: [] as string[],
  sessionFoldersState: vi.fn(),
}));

vi.mock("../../src/api", async () => {
  const helpers = await import("../workspace/helpers");
  helpers.createApiMock();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => {
          seen.calls.push(name);
          return helpers.mocks[name]?.(...args);
        };
      },
      has: (_t, name: string) => name in helpers.mocks,
    },
  );
});
vi.mock("../../src/workspace/sessionFoldersApi", () => ({
  sessionFoldersState: (...args: unknown[]) => {
    seen.calls.push("sessionFoldersState");
    return seen.sessionFoldersState(...args);
  },
}));
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  invoke: (cmd: string) => {
    seen.invokes.push(cmd);
    return new Promise(() => {});
  },
}));

const renderSidebar = async () => {
  const view = render(<SessionSidebar />);
  await screen.findByRole("option", { name: /Alpha work/ });
  await screen.findByRole("button", { name: OTHER_FOLDERS });
  return view;
};

const hiddenCount = () => {
  const text = showHiddenButton()?.textContent ?? "";
  const m = /\((\d+)\)/.exec(text);
  return m ? Number(m[1]) : 0;
};

beforeEach(() => {
  localStorage.clear();
  clearMarks();
  seen.calls.length = 0;
  seen.invokes.length = 0;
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

test("a_session_hides_and_shows_again", async () => {
  const first = await renderSidebar();
  expect(showHiddenButton()).not.toBeInTheDocument();

  await hideRow("Alpha older");
  await waitFor(() => expect(queryOption("Alpha older")).not.toBeInTheDocument());
  expect(option("Alpha work")).toBeInTheDocument();
  expect(storedIds()).toEqual(["a2"]);
  const more = await screen.findByRole("button", { name: "Show hidden sessions (1)" });
  for (const name of ["alpha", "beta", OTHER_FOLDERS])
    expect(precedes(group(name), more)).toBe(true);

  first.unmount();
  await renderSidebar();
  expect(queryOption("Alpha older")).not.toBeInTheDocument();
  fireEvent.click(await screen.findByRole("button", { name: "Show hidden sessions (1)" }));
  expect((await screen.findAllByText(/Alpha older/)).length).toBeGreaterThan(0);
  expect(within(group("alpha")).queryByRole("option", { name: /Alpha older/ })).toBeNull();

  await showInList("Alpha older");
  await waitFor(() =>
    expect(within(group("alpha")).getByRole("option", { name: /Alpha older/ })).toBeVisible(),
  );
  expect(storedIds()).toEqual([]);
  await waitFor(() => expect(showHiddenButton()).not.toBeInTheDocument());

  cleanup();
  const original = Storage.prototype.setItem;
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (
    this: Storage,
    key: string,
    value: string,
  ) {
    if (key === HIDDEN_SESSIONS_KEY) throw new Error("full");
    original.call(this, key, value);
  });
  await renderSidebar();
  await hideRow("Alpha older");
  vi.restoreAllMocks();
  expect(localStorage.getItem(HIDDEN_SESSIONS_KEY)).toBeNull();

  cleanup();
  localStorage.setItem(HIDDEN_SESSIONS_KEY, JSON.stringify(["a2"]));
  const read = Storage.prototype.getItem;
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(function (this: Storage, key) {
    if (key === HIDDEN_SESSIONS_KEY) throw new Error("denied");
    return read.call(this, key);
  });
  await renderSidebar();
  expect(option("Alpha older")).toBeInTheDocument();
  expect(showHiddenButton()).not.toBeInTheDocument();
});

test("hide_all_hides_the_group", async () => {
  await renderSidebar();
  await expandOtherFolders();
  for (const title of OTHER_TITLES) expect(option(title)).toBeInTheDocument();

  await hideAll();

  await waitFor(() => {
    for (const title of OTHER_TITLES) expect(queryOption(title)).not.toBeInTheDocument();
  });
  expect(new Set(storedIds())).toEqual(new Set(["t1", "g1", "n1", "e1"]));
  for (const title of ["Alpha work", "Alpha older", "Beta work"]) {
    expect(option(title)).toBeInTheDocument();
  }
  expect(await screen.findByRole("button", { name: "Show hidden sessions (4)" })).toBeVisible();
});

const fillers = (n: number) =>
  Array.from({ length: n }, (_, i) => `fake-hidden-${String(i).padStart(4, "0")}`);

test("hidden_sessions_are_capped", async () => {
  expect(HIDDEN_MAX).toBe(5_000);
  localStorage.setItem(HIDDEN_SESSIONS_KEY, JSON.stringify(fillers(HIDDEN_MAX - 1)));
  await renderSidebar();

  await hideRow("Alpha older");
  await waitFor(() => expect(storedIds()).toHaveLength(HIDDEN_MAX));
  let ids = storedIds();
  expect(ids).toContain("fake-hidden-0000");
  expect(ids).toContain("a2");

  await hideRow("Beta work");
  await waitFor(() => expect(storedIds()).toContain("b1"));
  ids = storedIds();
  expect(ids).toHaveLength(HIDDEN_MAX);
  expect(ids).not.toContain("fake-hidden-0000");
  expect(ids).toContain("fake-hidden-0001");
  expect(ids).toContain("a2");
  expect(queryOption("Alpha older")).not.toBeInTheDocument();
  expect(queryOption("Beta work")).not.toBeInTheDocument();
  expect(hiddenCount()).toBeGreaterThanOrEqual(2);
});

const CHANGES = /delete|remove|trash|write|save|rename|move|discard|archive|unlink|erase|purge/i;

test("nothing_is_deleted", async () => {
  await renderSidebar();
  await hideRow("Alpha older");
  await expandOtherFolders();
  await hideAll();
  await waitFor(() => expect(storedIds()).toContain("t1"));
  fireEvent.click(await screen.findByRole("button", { name: /^Show hidden sessions/ }));
  await showInList("Alpha older");
  await waitFor(() => expect(option("Alpha older")).toBeInTheDocument());

  const changing = [...seen.calls, ...seen.invokes].filter((name) => CHANGES.test(name));
  expect(changing).toEqual([]);
  for (const name of Object.keys(mocks)) {
    if (CHANGES.test(name)) expect(mocks[name]).not.toHaveBeenCalled();
  }
  for (const id of IDS) expect(sessionMarks(id)).toMatchObject({ archived: false });
});
