import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { item } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import {
  codeTexts,
  innermost,
  openTab,
  pressableWith,
  renderView,
  rowWith,
  textOf,
  waitRead,
} from "../config-view/render";
import { resetApi } from "../workspace/helpers";
import { setUpRows, withLevelItems } from "./fixtures";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpRows();
  localStorage.clear();
  configMocks.configOpen.mockImplementation((id: string) => Promise.resolve(`/fake/opened/${id}`));
});
afterEach(cleanup);

const SKILL_ROOT = "/home/fake/.agent/skills/fake-skill";

const expectHidden = (text: string) => {
  const el = screen.queryByText(text);
  if (el) expect(el).not.toBeVisible();
};

test("skill_rows_expand_to_files", async () => {
  configMocks.configOverview.mockResolvedValue(
    withLevelItems([
      item("cfg-16", "user", "skill", "fake-skill", { path: SKILL_ROOT }),
      item("cfg-17", "user", "skill", "fake-plain-skill"),
      item("cfg-18", "user", "skillFile", "scripts/fake-check.sh", {
        parent: "cfg-16",
        path: `${SKILL_ROOT}/scripts/fake-check.sh`,
      }),
      item("cfg-19", "user", "skillFile", "fake-notes.txt", {
        parent: "cfg-16",
        path: `${SKILL_ROOT}/fake-notes.txt`,
      }),
    ]),
  );
  const { openEditor } = await renderView();
  await waitRead();
  const panel = await openTab("Files");

  const toggle = within(panel).getByRole("button", { name: "Files of fake-skill" });
  expect(within(panel).queryByRole("button", { name: "Files of fake-plain-skill" })).toBeNull();
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  expectHidden("scripts/fake-check.sh");

  fireEvent.click(toggle);
  await waitFor(() => expect(toggle).toHaveAttribute("aria-expanded", "true"));
  const skill = rowWith(panel, "scripts/fake-check.sh", ["fake-notes.txt"]);
  expect(textOf(skill)).not.toContain("fake-plain-skill");

  fireEvent.click(pressableWith(skill, "scripts/fake-check.sh"));
  await waitFor(() => expect(configMocks.configOpen).toHaveBeenCalledWith("cfg-18"));
  await waitFor(() => expect(openEditor).toHaveBeenCalledWith("/fake/opened/cfg-18"));

  fireEvent.click(toggle);
  await waitFor(() => expect(toggle).toHaveAttribute("aria-expanded", "false"));
  await waitFor(() => expectHidden("scripts/fake-check.sh"));
});

const OUTSIDE = "Outside the agent's folders; open it from the file tree";
const MISSING = "Not found; the agent skips it";

const IMPORTS = [
  item("cfg-10", "project", "instructions", "fake-instructions.md"),
  item("cfg-30", "project", "instructions", "fake-rules.md", {
    parent: "cfg-10",
    importSpec: "@fake-rules.md",
  }),
  item("cfg-31", "project", "instructions", "fake-missing.md", {
    parent: "cfg-10",
    importSpec: "@./fake-missing.md",
    problem: MISSING,
  }),
  item("imp-1", "project", "instructions", "fake-outside.md", {
    parent: "cfg-10",
    importSpec: "@~/fake-elsewhere/fake-outside.md",
    readOnly: OUTSIDE,
    path: "/home/fake/fake-elsewhere/fake-outside.md",
  }),
  item("cfg-32", "project", "instructions", "fake-deeper.md", {
    parent: "cfg-30",
    importSpec: "@fake-deeper.md",
  }),
];

const holder = (el: Element): Element =>
  el.closest("li, [role=listitem], [role=treeitem]") ?? (el.parentElement as Element);

test("instruction_rows_expand_to_imports", async () => {
  configMocks.configOverview.mockResolvedValue(withLevelItems(IMPORTS));
  const { openEditor } = await renderView();
  await waitRead();
  const panel = await openTab("Files");

  const toggle = within(panel).getByRole("button", { name: "Imports of fake-instructions.md" });
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  for (const c of Array.from(panel.querySelectorAll("code")))
    if (c.textContent === "@fake-rules.md") expect(c).not.toBeVisible();
  fireEvent.click(toggle);
  await waitFor(() => expect(toggle).toHaveAttribute("aria-expanded", "true"));
  const inner = within(panel).queryByRole("button", { name: "Imports of fake-rules.md" });
  if (inner && inner.getAttribute("aria-expanded") === "false") fireEvent.click(inner);
  await waitFor(() => expect(codeTexts(panel)).toContain("@fake-deeper.md"));

  const codes = codeTexts(panel);
  for (const spec of ["@fake-rules.md", "@./fake-missing.md", "@~/fake-elsewhere/fake-outside.md"])
    expect(codes).toContain(spec);
  expect(textOf(rowWith(panel, "@./fake-missing.md", [MISSING]))).not.toContain(OUTSIDE);
  const outside = rowWith(panel, "@~/fake-elsewhere/fake-outside.md", [OUTSIDE]);
  expect(textOf(outside)).not.toContain(MISSING);

  const live = [
    ...within(outside).queryAllByRole("button"),
    ...within(outside).queryAllByRole("link"),
  ].filter((el) => !(el as HTMLButtonElement).disabled);
  for (const el of live) fireEvent.click(el);
  fireEvent.click(innermost(outside, "@~/fake-elsewhere/fake-outside.md"));
  await Promise.resolve();
  expect(configMocks.configOpen).not.toHaveBeenCalledWith("imp-1");

  const rules = holder(innermost(panel, "@fake-rules.md"));
  const deeper = holder(innermost(panel, "@fake-deeper.md"));
  const missing = holder(innermost(panel, "@./fake-missing.md"));
  expect(rules).not.toBe(deeper);
  expect(rules.contains(deeper)).toBe(true);
  expect(missing.contains(deeper)).toBe(false);

  const opener = [
    ...within(rules as HTMLElement).queryAllByRole("button"),
    ...within(rules as HTMLElement).queryAllByRole("link"),
  ].find((el) => !el.hasAttribute("aria-expanded") && el.textContent?.includes("fake-rules"));
  if (!opener) throw new Error("the inside import offers no open");
  fireEvent.click(opener);
  await waitFor(() => expect(configMocks.configOpen).toHaveBeenCalledWith("cfg-30"));
  await waitFor(() => expect(openEditor).toHaveBeenCalledWith("/fake/opened/cfg-30"));
  expect(configMocks.configOpen).not.toHaveBeenCalledWith("imp-1");
});
