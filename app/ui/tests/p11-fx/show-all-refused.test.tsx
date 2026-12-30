import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SessionSidebar } from "../../src/SessionSidebar";
import {
  clearMarks,
  expandOtherFolders,
  HIDDEN_SESSIONS_KEY,
  hideAll,
  OTHER_FOLDERS,
  precedes,
  ROWS,
  STATES,
  storedIds,
} from "../p10-sessions/fixtures";
import { line, SHOW_ALL } from "../p11-sessions/fixtures";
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

const renderSidebar = async () => {
  const view = render(<SessionSidebar />);
  await screen.findByRole("option", { name: /Alpha work/ });
  return view;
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

test("a_refused_show_all_says_so_and_keeps_the_list", async () => {
  await renderSidebar();
  await screen.findByRole("button", { name: OTHER_FOLDERS });
  await expandOtherFolders();
  await hideAll();
  const showAll = await screen.findByRole("button", { name: SHOW_ALL });
  const before = storedIds();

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
  fireEvent.click(showAll);
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent("Peroun could not save this change.");
  expect(precedes(line("Other folders: 4 hidden"), alert)).toBe(true);
  vi.restoreAllMocks();
  expect(storedIds()).toEqual(before);
  expect(screen.getByRole("button", { name: SHOW_ALL })).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: SHOW_ALL }));
  await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
});
