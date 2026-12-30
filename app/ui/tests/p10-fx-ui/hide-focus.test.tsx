import "@testing-library/jest-dom/vitest";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SessionSidebar } from "../../src/SessionSidebar";
import {
  chooseFromMenu,
  clearMarks,
  OTHER_FOLDERS,
  option,
  queryOption,
  ROWS,
  STATES,
} from "../p10-sessions/fixtures";
import { mocks } from "../workspace/helpers";

const seen = vi.hoisted(() => ({ sessionFoldersState: vi.fn() }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/workspace/sessionFoldersApi", () => ({
  sessionFoldersState: (...args: unknown[]) => seen.sessionFoldersState(...args),
}));
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  invoke: () => new Promise(() => {}),
}));

beforeEach(() => {
  localStorage.clear();
  clearMarks();
  mocks.listSessions.mockResolvedValue(ROWS);
  mocks.searchSessions.mockResolvedValue([]);
  seen.sessionFoldersState.mockReset().mockResolvedValue(STATES);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMarks();
  localStorage.clear();
});

test("hiding_a_session_gives_focus_to_the_next_row", async () => {
  render(<SessionSidebar />);
  await screen.findByRole("option", { name: /Alpha work/ });
  await screen.findByRole("button", { name: OTHER_FOLDERS });
  const row = option("Alpha work");
  act(() => row.focus());
  await chooseFromMenu(row, "Hide from the list");
  await waitFor(() => expect(queryOption("Alpha work")).not.toBeInTheDocument());
  await act(async () => new Promise((r) => setTimeout(r, 20)));
  const now = document.activeElement as HTMLElement;
  expect(now).not.toBe(document.body);
  expect(now.getAttribute("role")).toBe("option");
  expect(now.getAttribute("aria-label")).not.toMatch(/Alpha work/);
});

test("hide_all_says_which_group_it_hides", async () => {
  render(<SessionSidebar />);
  await screen.findByRole("button", { name: OTHER_FOLDERS });
  const hideAll = await screen.findByRole("button", { name: "Hide all" });
  expect(hideAll.getAttribute("aria-description")).toBe(`Hides every session in ${OTHER_FOLDERS}`);
});
