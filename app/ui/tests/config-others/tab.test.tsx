import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { codeTexts, openTab, renderView, rowWith, textOf, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";
import { HTML, NOTE, openOthers, READ_ONLY_LINE, RLO, setUpOthers, TAG } from "./fixtures";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpOthers();
  localStorage.clear();
});
afterEach(cleanup);

const OLD_LINE = "Other agents keep their own configuration.";

test("other_agents_tab_lists_agents_and_files", async () => {
  await renderView();
  await waitRead();
  const tabs = screen.getAllByRole("tab");
  expect(tabs).toHaveLength(4);
  expect(tabs[3]).toHaveAccessibleName("Other agents");
  expect(tabs[2]).toHaveAccessibleName(/^Files/);
  await openTab("Settings");
  expect(textOf(document.body)).not.toContain(OLD_LINE);

  const panel = await openOthers();
  await waitFor(() => expect(configMocks.configOtherAgents).toHaveBeenCalledWith(null));
  await waitFor(() => expect(codeTexts(panel)).toContain("gemini"));

  const headings = within(panel).getAllByRole("heading");
  for (const id of ["gemini", "fake-agent-two"])
    expect(headings.some((h) => h.querySelector("code")?.textContent === id)).toBe(true);
  const gemini = rowWith(panel, "Fake user settings", ["Fake system settings", "gemini"]);
  expect(textOf(gemini)).toContain("Installed");
  expect(textOf(gemini)).not.toContain("Not found");
  expect(textOf(gemini)).not.toContain(NOTE);
  const other = rowWith(panel, NOTE, ["fake-agent-two", "Not found"]);
  expect(textOf(other)).not.toContain("Fake user settings");

  const user = rowWith(panel, "Fake user settings", ["User"]);
  expect(textOf(user)).toMatch(/2(\.0)?\s?KiB|2,?048/);
  expect(textOf(user)).not.toContain("Not present");
  const system = rowWith(panel, "Fake system settings", ["System", "Not present"]);
  expect(textOf(system)).not.toContain("Fake user settings");
  expect(textOf(panel)).toContain(READ_ONLY_LINE);
  expect(textOf(panel)).not.toContain(OLD_LINE);
  for (const word of ["Claude", "Gemini", "Anthropic", "Google"])
    expect(textOf(panel)).not.toContain(word);

  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() => expect(configMocks.configOtherAgents).toHaveBeenCalledTimes(2));
});

const marks = (scope: Element, mark: string) =>
  Array.from(scope.querySelectorAll("*")).filter(
    (el) => el.children.length === 0 && el.textContent === mark,
  );

test("other_text_pane_is_inert", async () => {
  await renderView();
  await waitRead();
  const panel = await openOthers();
  await waitFor(() => expect(textOf(panel)).toContain("Fake user settings"));

  const present = [
    ...within(panel).queryAllByRole("button"),
    ...within(panel).queryAllByRole("link"),
  ].find((el) => el.textContent?.includes("Fake user settings"));
  if (!present) throw new Error("the present file cannot be chosen");
  fireEvent.click(present);
  await waitFor(() => expect(configMocks.configOtherText).toHaveBeenCalledWith("oth-1"));
  const back = await screen.findByRole("button", { name: /^Back/ });
  const pre = await waitFor(() => {
    const found = document.querySelector("pre");
    expect(found?.textContent ?? "").toContain("fakeKey");
    return found as HTMLPreElement;
  });

  expect(document.querySelector("img")).toBeNull();
  const shown = pre.textContent ?? "";
  expect(shown).toContain(HTML);
  expect(shown).not.toContain(RLO);
  expect(shown).not.toContain(TAG);
  expect(shown).toContain("<U+202E>gnp.fake<U+E0041>");
  expect(marks(pre, "<U+202E>").length).toBeGreaterThanOrEqual(1);
  expect(marks(pre, "<U+E0041>").length).toBeGreaterThanOrEqual(1);
  expect(textOf(document.body)).toContain("3 values hidden");
  expect(textOf(document.body)).toContain("Cut at 1 MiB");
  expect(textOf(document.body)).toContain(READ_ONLY_LINE);
  expect(screen.queryByRole("button", { name: /open in editor/i })).toBeNull();
  expect(screen.queryByRole("textbox")).toBeNull();

  fireEvent.click(back);
  await waitFor(() => expect(document.querySelector("pre")).toBeNull());
  expect(textOf(screen.getByRole("tabpanel"))).toContain("Fake system settings");
  expect(configMocks.configOtherText).toHaveBeenCalledTimes(1);
});
