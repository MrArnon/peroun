import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SettingsView } from "../../src/workspace/SettingsView";
import { HIDDEN_SESSIONS_KEY } from "../p10-sessions/fixtures";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { GROUPS_KEY, KEPT_KEY, REFUSED, SHOW_GROUP, store } from "./fixtures";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

const fromAnotherWindow = (key: string, value: readonly string[]) =>
  act(() => {
    const newValue = JSON.stringify(value);
    localStorage.setItem(key, newValue);
    window.dispatchEvent(new StorageEvent("storage", { key, newValue }));
  });

const refuseHiddenSessions = () => {
  const set = Storage.prototype.setItem;
  return vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (
    this: Storage,
    key: string,
    value: string,
  ) {
    if (key === HIDDEN_SESSIONS_KEY) throw new Error("fake quota");
    set.call(this, key, value);
  });
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("the_refusal_ends_when_the_row_changes_elsewhere", async () => {
  store(HIDDEN_SESSIONS_KEY, ["t1", "g1", "a2"]);
  store(KEPT_KEY, ["t1", "g1"]);
  render(<SettingsView />);
  const spy = refuseHiddenSessions();
  fireEvent.click(screen.getByRole("button", { name: SHOW_GROUP }));
  expect(await screen.findByText(REFUSED)).toBeVisible();
  spy.mockRestore();

  fromAnotherWindow(HIDDEN_SESSIONS_KEY, ["g1", "a2"]);
  await waitFor(() => expect(screen.getByText(/1 hidden session/)).toBeVisible());
  expect(screen.queryByText(REFUSED)).not.toBeInTheDocument();
});

test("the_refusal_ends_when_a_repository_is_shown", async () => {
  store(GROUPS_KEY, ["alpha"]);
  store(HIDDEN_SESSIONS_KEY, ["t1", "a2"]);
  store(KEPT_KEY, ["t1"]);
  render(<SettingsView />);
  const spy = refuseHiddenSessions();
  fireEvent.click(screen.getByRole("button", { name: SHOW_GROUP }));
  expect(await screen.findByText(REFUSED)).toBeVisible();
  spy.mockRestore();

  fireEvent.click(screen.getByRole("button", { name: "Show alpha" }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Show alpha" })).toBeNull());
  expect(screen.queryByText(REFUSED)).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: SHOW_GROUP })).toBeVisible();
});
