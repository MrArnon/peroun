import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SessionSidebar } from "../../src/SessionSidebar";
import { setSessionMarks } from "../../src/workspace/sessionMeta";
import {
  clearMarks,
  HIDDEN_SESSIONS_KEY,
  NO_FOLDER_KEY,
  ROWS,
  STATES,
  storedIds,
} from "../p10-sessions/fixtures";
import { mocks } from "../workspace/helpers";
import { GROUPS_KEY, KEPT_KEY, keptCleared, line, queryLine, SHOW_ALL, store } from "./fixtures";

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
  render(<SessionSidebar />);
  await screen.findByRole("option", { name: /Alpha work/ });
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

test("a_pinned_hidden_session_is_not_counted", async () => {
  setSessionMarks("t1", { pinned: true });
  store(HIDDEN_SESSIONS_KEY, ["t1", "g1"]);
  await renderSidebar();
  await screen.findByRole("button", { name: "Show hidden sessions (2)" });
  await waitFor(() => line("Other folders: 1 hidden"));
  expect(queryLine("Other folders: 2 hidden")).toBeNull();
});

test("show_all_with_the_group_hidden_focuses_the_list", async () => {
  store(GROUPS_KEY, [NO_FOLDER_KEY]);
  store(HIDDEN_SESSIONS_KEY, ["t1", "g1"]);
  store(KEPT_KEY, ["t1", "g1"]);
  await renderSidebar();
  fireEvent.click(await screen.findByRole("button", { name: SHOW_ALL }));

  await waitFor(() => expect(storedIds()).toEqual([]));
  expect(keptCleared()).toBe(true);
  const nav = screen.getByRole("navigation", { name: "Session history" });
  await waitFor(() => {
    expect(document.activeElement).not.toBe(document.body);
    expect(nav.contains(document.activeElement)).toBe(true);
  });
});
