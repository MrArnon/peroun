import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SessionSidebar } from "../../src/SessionSidebar";
import {
  clearMarks,
  expandOtherFolders,
  HIDDEN_SESSIONS_KEY,
  hideAll,
  hideRow,
  OTHER_FOLDERS,
  option,
  ROWS,
  STATES,
} from "../p10-sessions/fixtures";
import { KEPT_KEY, line, queryLine, REFUSED, SHOW_ALL } from "../p11-sessions/fixtures";
import { mocks } from "../workspace/helpers";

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

const refuseHiddenWrites = () => {
  const set = Storage.prototype.setItem;
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (
    this: Storage,
    key: string,
    value: string,
  ) {
    if (key === HIDDEN_SESSIONS_KEY) throw new Error("fake quota");
    set.call(this, key, value);
  });
  const remove = Storage.prototype.removeItem;
  vi.spyOn(Storage.prototype, "removeItem").mockImplementation(function (
    this: Storage,
    key: string,
  ) {
    if (key === HIDDEN_SESSIONS_KEY) throw new Error("fake quota");
    remove.call(this, key);
  });
};

// Another window shows every hidden session: the list is emptied and the page hears of it.
const shownElsewhere = () =>
  act(() => {
    localStorage.setItem(KEPT_KEY, "[]");
    localStorage.setItem(HIDDEN_SESSIONS_KEY, "[]");
    window.dispatchEvent(
      new StorageEvent("storage", { key: HIDDEN_SESSIONS_KEY, newValue: "[]" }),
    );
  });

const refusedAlerts = () =>
  screen.queryAllByRole("alert").filter((a) => (a.textContent ?? "").includes(REFUSED));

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

test("a_stale_refusal_does_not_come_back", async () => {
  render(<SessionSidebar />);
  await screen.findByRole("option", { name: /Alpha work/ });
  await screen.findByRole("button", { name: OTHER_FOLDERS });
  await expandOtherFolders();
  await hideAll();
  await waitFor(() => line("Other folders: 4 hidden"));

  refuseHiddenWrites();
  fireEvent.click(await screen.findByRole("button", { name: SHOW_ALL }));
  await waitFor(() => expect(refusedAlerts()).toHaveLength(1));
  vi.restoreAllMocks();

  shownElsewhere();
  await waitFor(() => expect(queryLine("Other folders:")).toBeNull());
  expect(screen.queryByRole("button", { name: SHOW_ALL })).not.toBeInTheDocument();
  expect(refusedAlerts()).toHaveLength(0);

  await expandOtherFolders();
  await waitFor(() => expect(option("Scratch run")).toBeInTheDocument());
  await hideRow("Scratch run");
  await waitFor(() => line("Other folders: 1 hidden"));
  expect(screen.getByRole("button", { name: SHOW_ALL })).toBeInTheDocument();
  expect(refusedAlerts()).toHaveLength(0);
  expect(screen.queryByText(REFUSED)).not.toBeInTheDocument();
});
