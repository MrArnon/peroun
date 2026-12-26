import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  api,
  CUSTOM,
  codeTexts,
  customRow,
  follows,
  innermost,
  innermostAll,
  list,
  ROW_A,
  ROW_B,
  renderSettings,
  resetMocks,
  tableRow,
  waitShown,
} from "./harness";

vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());
vi.mock("../../src/api", async (importOriginal) =>
  (await import("./harness")).apiMock(importOriginal as () => Promise<Record<string, unknown>>),
);
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));

beforeEach(() => resetMocks());
afterEach(cleanup);

const NOTICE = "Fake notice: the agent settings were reset";

test("lists_the_default_agent_then_rows_and_custom", async () => {
  api.agentsList.mockResolvedValue(list([ROW_A, ROW_B, CUSTOM], NOTICE));
  await renderSettings();
  await waitShown(NOTICE);

  const notice = innermost(NOTICE);
  expect(innermostAll(NOTICE)).toHaveLength(1);
  const defaultAgent = innermost("Default agent");
  const a = within(tableRow(ROW_A)).getByText(ROW_A.name);
  const b = within(tableRow(ROW_B)).getByText(ROW_B.name);
  const c = innermost(CUSTOM.name);
  expect(follows(notice, defaultAgent)).toBe(true);
  expect(follows(defaultAgent, a)).toBe(true);
  expect(follows(a, b)).toBe(true);
  expect(follows(b, c)).toBe(true);

  for (const row of [ROW_A, ROW_B]) {
    const badge = within(tableRow(row)).getByText(row.name);
    expect(badge.closest("code")).not.toBeNull();
    expect(badge.closest('[title="Agent"]')).not.toBeNull();
  }
  for (const name of ["Choose program…", "Check", "Forget", "Read sessions"]) {
    for (const button of screen.queryAllByRole("button", { name })) {
      expect(follows(a, button)).toBe(true);
    }
  }

  const rowA = tableRow(ROW_A);
  expect(rowA.textContent).toContain("Licence: MIT");
  expect(rowA.textContent).toContain(ROW_A.found as string);
  expect(within(rowA).getByRole("button", { name: "Check" })).toBeEnabled();
  expect(within(rowA).getByRole("button", { name: "Forget" })).toBeEnabled();
  expect(within(rowA).getByRole("button", { name: "Read sessions" })).toBeEnabled();
  expect(within(rowA).queryByRole("button", { name: "Use the default" })).toBeNull();

  const rowB = tableRow(ROW_B);
  expect(rowB.textContent).toContain("Licence: Apache-2.0");
  expect(within(rowB).queryByRole("button", { name: "Forget" })).toBeNull();
  expect(within(rowB).queryByRole("button", { name: "Read sessions" })).toBeNull();

  const custom = customRow(CUSTOM);
  expect(codeTexts(custom)).toContain(CUSTOM.command);
  expect(within(custom).getByRole("button", { name: "Edit" })).toBeEnabled();
  expect(within(custom).getByRole("button", { name: "Remove" })).toBeEnabled();
  expect(screen.getByRole("button", { name: "Add agent…" })).toBeEnabled();
});

test("found_paths_and_not_found_hints", async () => {
  await renderSettings();
  const rowA = tableRow(ROW_A);
  expect(rowA.textContent).toContain(ROW_A.found as string);
  expect(rowA.textContent).not.toContain("Not found");
  expect(codeTexts(rowA)).not.toContain("npm");

  const rowB = tableRow(ROW_B);
  expect(rowB.textContent).toContain("Not found; install it with");
  const hint = within(rowB).getByText("uv");
  expect(hint.closest("code")).not.toBeNull();
  expect(hint.closest("code")?.textContent).toBe("uv");
  expect(codeTexts(rowB).filter((t) => t !== ROW_B.name)).toEqual(["uv"]);

  const shown = document.body.textContent ?? "";
  for (const piece of ["@", "install -g", "tool install", "pip install", "npx"]) {
    expect(shown).not.toContain(piece);
  }
});

const RLO = "\u202E";
const MARK = "<U+202E>";

test("commands_are_code_text", async () => {
  const row: typeof ROW_A = {
    ...ROW_A,
    name: `fake-<img src=x>${RLO}gnp --acp`,
    command: `fake-<img src=x>${RLO}gnp --acp`,
    found: `/fake/bin/<img src=x>${RLO}path`,
  };
  const custom: typeof CUSTOM = {
    ...CUSTOM,
    name: `Fake <img src=x>${RLO}name`,
    command: `/fake/bin/<img src=x>${RLO}custom --fake`,
  };
  api.agentsList.mockResolvedValue(list([row, custom]));
  await renderSettings(`Fake <img src=x>${MARK}name`);

  expect(document.querySelector("img")).toBeNull();
  const shown = document.body.textContent ?? "";
  expect(shown).not.toContain(RLO);
  expect(shown).toContain(`fake-<img src=x>${MARK}gnp --acp`);
  expect(shown).toContain(`/fake/bin/<img src=x>${MARK}path`);
  expect(shown).toContain(`Fake <img src=x>${MARK}name`);
  expect(shown).toContain(`/fake/bin/<img src=x>${MARK}custom --fake`);

  const codes = codeTexts(document.body);
  expect(codes).toContain(`fake-<img src=x>${MARK}gnp --acp`);
  expect(codes).toContain(`/fake/bin/<img src=x>${MARK}custom --fake`);
});
