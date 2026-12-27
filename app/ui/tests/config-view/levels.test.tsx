import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import {
  item,
  LEVEL_WORDS,
  levelInfo,
  overview,
  TEXT_LINKS_OUT,
  TEXT_MANAGED,
  TEXT_SET_EACH_SESSION,
} from "./fixtures";
import { configMocks, resetConfigApi } from "./mocks";
import { codeTexts, levelsList, openTab, renderView, rowWith, textOf, waitRead } from "./render";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

const ROOTS = ["/fake/managed", "/fake/alpha/.agent", "/fake/alpha", "/fake/home/.agent"];

test("levels_show_highest_first", async () => {
  const base = overview();
  const levels = base.levels.map((l) =>
    l.level === "project" ? { ...l, truncated: 12, unreadable: 2 } : l,
  );
  configMocks.configOverview.mockResolvedValue({
    ...base,
    levels,
    commandLine: { model: "fake-model-x", mode: "plan", profile: "Fake profile one" },
  });
  await renderView();
  await waitRead();
  await openTab("Settings");

  const list = levelsList();
  const text = textOf(list);
  const at = Object.values(LEVEL_WORDS).map((word) => text.indexOf(word));
  for (const i of at) expect(i).toBeGreaterThanOrEqual(0);
  expect([...at].sort((a, b) => a - b)).toEqual(at);
  for (const root of ROOTS) expect(codeTexts(list)).toContain(root);

  const project = rowWith(list, "12 more not listed", ["Project"]);
  expect(textOf(project)).toContain("2 could not be read");
  expect(textOf(project)).not.toContain("User");

  const commandLine = rowWith(list, "fake-model-x", ["Command line"]);
  expect(textOf(commandLine)).toContain("plan");
  expect(textOf(commandLine)).toContain("Fake profile one");
  expect(textOf(list)).not.toContain(TEXT_SET_EACH_SESSION);

  configMocks.configOverview.mockResolvedValue(overview());
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitRead(2);
  const unset = rowWith(levelsList(), TEXT_SET_EACH_SESSION, ["Command line"]);
  expect(textOf(unset)).not.toContain("fake-model-x");
});

test("read_only_levels_say_why", async () => {
  const base = overview();
  const linked = item("cfg-9", "user", "agent", "fake-linked", { readOnly: TEXT_LINKS_OUT });
  const levels = base.levels.map((l) =>
    l.level === "user" ? levelInfo("user", l.root, [...l.items, linked]) : l,
  );
  configMocks.configOverview.mockResolvedValue({ ...base, levels });
  await renderView();
  await waitRead();
  await openTab("Settings");

  const managed = rowWith(levelsList(), TEXT_MANAGED, ["Managed"]);
  expect(textOf(managed)).not.toContain("User");

  const files = await openTab("Files");
  const row = rowWith(files, "fake-linked", [TEXT_LINKS_OUT]);
  expect(codeTexts(row)).toContain("fake-linked");
});
