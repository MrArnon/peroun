import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SettingsView } from "../../src/workspace/SettingsView";
import { HIDDEN_SESSIONS_KEY, storedIds } from "../p10-sessions/fixtures";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import {
  countWrites,
  GROUPS_KEY,
  HINT,
  KEPT_KEY,
  keptCleared,
  keptIds,
  REFUSED,
  SHOW_GROUP,
  store,
} from "./fixtures";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

const showGroup = () => screen.queryByRole("button", { name: SHOW_GROUP });
const hint = () => screen.queryByText(HINT);
const listOf = (el: Element) => el.closest("ul, ol, [role='list']");

const fromAnotherWindow = (key: string, value: readonly string[]) =>
  act(() => {
    const newValue = JSON.stringify(value);
    localStorage.setItem(key, newValue);
    window.dispatchEvent(new StorageEvent("storage", { key, newValue }));
  });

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

test("settings_lists_other_folders", () => {
  store(HIDDEN_SESSIONS_KEY, ["t1", "g1", "a2"]);
  store(KEPT_KEY, ["t1", "g1", "fake-kept-shown-again"]);
  render(<SettingsView />);

  expect(screen.getByRole("heading", { name: "Hidden repositories", level: 4 })).toBeVisible();
  const show = screen.getByRole("button", { name: SHOW_GROUP });
  const list = listOf(show) as HTMLElement;
  expect(list).not.toBeNull();
  expect(within(list).getByText("Other folders")).toBeVisible();
  expect(within(list).getByText(/2 hidden sessions/)).toBeVisible();
  expect(show).toHaveTextContent("Show");
  expect(hint()).not.toBeInTheDocument();

  cleanup();
  store(GROUPS_KEY, ["alpha"]);
  render(<SettingsView />);
  const repo = screen.getByRole("button", { name: "Show alpha" });
  const group = screen.getByRole("button", { name: SHOW_GROUP });
  expect(listOf(group)).toBe(listOf(repo));
  expect(screen.getAllByRole("heading", { name: "Hidden repositories" })).toHaveLength(1);
  expect(hint()).not.toBeInTheDocument();
});

test("settings_show_brings_it_back", async () => {
  store(GROUPS_KEY, ["alpha"]);
  store(HIDDEN_SESSIONS_KEY, ["t1", "g1", "a2"]);
  store(KEPT_KEY, ["t1", "g1"]);
  render(<SettingsView />);

  const writes = countWrites();
  fireEvent.click(screen.getByRole("button", { name: SHOW_GROUP }));
  await waitFor(() => expect(showGroup()).not.toBeInTheDocument());
  writes.restore();

  expect(writes.of(HIDDEN_SESSIONS_KEY)).toBe(1);
  expect(writes.of(KEPT_KEY)).toBe(1);
  expect(writes.of(GROUPS_KEY)).toBe(0);
  expect(storedIds()).toEqual(["a2"]);
  expect(keptCleared()).toBe(true);
  expect(JSON.parse(localStorage.getItem(GROUPS_KEY) ?? "[]")).toEqual(["alpha"]);
  const repo = screen.getByRole("button", { name: "Show alpha" });
  expect(repo).toBeVisible();
  expect(within(listOf(repo) as HTMLElement).queryByText(/hidden session/)).toBeNull();
  expect(within(listOf(repo) as HTMLElement).queryByText("Other folders")).toBeNull();
  expect(hint()).not.toBeInTheDocument();
  expect(screen.queryByText(REFUSED)).not.toBeInTheDocument();
});

test("other_windows_follow", async () => {
  render(<SettingsView />);
  expect(hint()).toBeInTheDocument();
  expect(showGroup()).not.toBeInTheDocument();

  store(HIDDEN_SESSIONS_KEY, ["t1", "g1"]);
  fromAnotherWindow(KEPT_KEY, ["t1", "g1"]);
  await waitFor(() => expect(showGroup()).toBeInTheDocument());
  expect(screen.getByText(/2 hidden sessions/)).toBeVisible();
  expect(hint()).not.toBeInTheDocument();

  fromAnotherWindow(GROUPS_KEY, ["beta"]);
  await waitFor(() => expect(screen.getByRole("button", { name: "Show beta" })).toBeVisible());
  expect(showGroup()).toBeInTheDocument();

  fromAnotherWindow(HIDDEN_SESSIONS_KEY, ["g1"]);
  await waitFor(() => expect(screen.getByText(/1 hidden session/)).toBeVisible());

  fromAnotherWindow(HIDDEN_SESSIONS_KEY, []);
  await waitFor(() => expect(showGroup()).not.toBeInTheDocument());
  expect(screen.getByRole("button", { name: "Show beta" })).toBeVisible();
  expect(hint()).not.toBeInTheDocument();

  fromAnotherWindow(GROUPS_KEY, []);
  await waitFor(() => expect(hint()).toBeInTheDocument());
  expect(screen.queryByRole("heading", { name: "Hidden repositories" })).not.toBeInTheDocument();
});

test("the_hint_shows_only_when_nothing_is_hidden", () => {
  const cases: {
    groups?: string[];
    sessions?: string[];
    kept?: string[];
    hint: boolean;
  }[] = [
    { hint: true },
    { groups: [], sessions: [], kept: [], hint: true },
    { sessions: ["a2", "t1"], hint: true },
    { sessions: ["a2"], kept: ["t1", "g1"], hint: true },
    { sessions: ["t1"], kept: ["t1", "g1"], hint: false },
    { groups: ["alpha"], hint: false },
    { groups: ["alpha"], sessions: ["t1"], kept: ["t1"], hint: false },
  ];
  for (const c of cases) {
    localStorage.clear();
    if (c.groups) store(GROUPS_KEY, c.groups);
    if (c.sessions) store(HIDDEN_SESSIONS_KEY, c.sessions);
    if (c.kept) store(KEPT_KEY, c.kept);
    render(<SettingsView />);
    const label = JSON.stringify(c);
    if (c.hint) {
      expect(screen.getAllByText(HINT), label).toHaveLength(1);
      expect(showGroup(), label).not.toBeInTheDocument();
      expect(screen.queryByRole("heading", { name: "Hidden repositories" }), label).toBeNull();
    } else {
      expect(hint(), label).not.toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Hidden repositories" }), label).toBeVisible();
    }
    expect(showGroup() !== null, label).toBe((c.kept ?? []).some((id) => c.sessions?.includes(id)));
    cleanup();
  }
});

test("a_refused_write_keeps_the_list", async () => {
  store(HIDDEN_SESSIONS_KEY, ["t1", "g1", "a2"]);
  store(KEPT_KEY, ["t1", "g1"]);
  render(<SettingsView />);

  const set = Storage.prototype.setItem;
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (
    this: Storage,
    key: string,
    value: string,
  ) {
    if (key === HIDDEN_SESSIONS_KEY) throw new Error("fake quota");
    set.call(this, key, value);
  });
  fireEvent.click(screen.getByRole("button", { name: SHOW_GROUP }));

  expect(await screen.findByText(REFUSED)).toBeVisible();
  vi.restoreAllMocks();
  expect(showGroup()).toBeInTheDocument();
  expect(screen.getByText(/2 hidden sessions/)).toBeVisible();
  expect(storedIds()).toEqual(["t1", "g1", "a2"]);
  expect(keptIds()).toEqual(["t1", "g1"]);
  expect(hint()).not.toBeInTheDocument();
});
