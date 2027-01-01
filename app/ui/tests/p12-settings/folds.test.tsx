import "@testing-library/jest-dom/vitest";
import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import {
  body,
  CATEGORIES,
  click,
  expectFolded,
  foldAll,
  heading,
  IDS,
  KEY,
  NAMES,
  otherWindow,
  press,
  renderSettings,
  stored,
  TOOL_DETAILS,
  toggle,
} from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value: vi.fn(),
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const toolDetails = () =>
  screen.queryByRole("checkbox", { name: TOOL_DETAILS }) ??
  screen.queryByRole("switch", { name: TOOL_DETAILS });

const keyWrites = (spy: { mock: { calls: unknown[][] } }) =>
  spy.mock.calls.filter(([key]) => key === KEY);

test("the_categories_in_order", async () => {
  const { container } = await renderSettings();
  await waitFor(() => expect(container.querySelector(".agent-settings")).not.toBeNull());
  const headings = within(container).getAllByRole("heading", { level: 3 });
  expect(headings.map((h) => h.textContent?.replace(/^[▾▸]\s*/, ""))).toEqual(NAMES);
  headings.forEach((h, i) => {
    expect(h).toHaveAccessibleName(NAMES[i]);
    const buttons = within(h).getAllByRole("button");
    expect(buttons, `${NAMES[i]} holds one button`).toHaveLength(1);
    const button = buttons[0] as HTMLElement;
    expect(button.tagName).toBe("BUTTON");
    expect(button).toHaveClass("settings-fold-toggle");
    expect(button).toHaveAttribute("aria-expanded", "true");
    const id = button.getAttribute("aria-controls");
    expect(id).toBeTruthy();
    const target = document.getElementById(id as string);
    expect(target, `${NAMES[i]}'s aria-controls names an element`).not.toBeNull();
    expect(target?.hidden).toBe(false);
    expect(h.contains(target)).toBe(false);
  });
});

test("a_toggle_folds_and_unfolds", async () => {
  await renderSettings();
  await waitFor(() => expect(toolDetails()).not.toBeNull());
  const chat = toggle("Chat");

  click(chat);
  expect(chat).toHaveAttribute("aria-expanded", "false");
  expect(body("Chat").hidden).toBe(true);
  expect(toolDetails()).toBeNull();
  expectFolded(["Chat"]);

  act(() => chat.focus());
  press(chat, "Enter");
  expect(chat).toHaveAttribute("aria-expanded", "true");
  expect(body("Chat").hidden).toBe(false);
  expect(toolDetails()).not.toBeNull();
  expect(chat).toHaveFocus();

  press(chat, " ");
  expect(chat).toHaveAttribute("aria-expanded", "false");
  expect(toolDetails()).toBeNull();
  expect(chat).toHaveFocus();

  press(chat, " ");
  expect(chat).toHaveAttribute("aria-expanded", "true");
  expect(chat).toHaveFocus();
  expectFolded([]);
});

test("the_fold_is_stored", async () => {
  await renderSettings();
  expect(stored()).toEqual([]);
  click(toggle("Chat"));
  click(toggle("Viewers"));
  expect(stored()).toEqual(["chat", "viewers"]);
  expectFolded(["Chat", "Viewers"]);
  cleanup();

  await renderSettings();
  expectFolded(["Chat", "Viewers"]);
  click(toggle("Chat"));
  expect(stored()).toEqual(["viewers"]);
  expectFolded(["Viewers"]);
});

test("bad_storage_folds_nothing", async () => {
  for (const raw of ["{not json", '{"chat":true}', '"chat"', "42", "null", "true"]) {
    localStorage.setItem(KEY, raw);
    await renderSettings();
    expectFolded(NAMES);
    cleanup();
  }
  localStorage.setItem(KEY, "[]");
  await renderSettings();
  expectFolded([]);
  cleanup();

  localStorage.setItem(KEY, JSON.stringify(["chat", "fake-unknown", "chat", 7, null, "viewers"]));
  await renderSettings();
  expectFolded(["Chat", "Viewers"]);

  click(toggle("Sessions"));
  const list = stored() as string[];
  expect(Array.isArray(list)).toBe(true);
  expect(new Set(list)).toEqual(new Set(["chat", "viewers", "sessions"]));
  expect(list).toHaveLength(3);
});

test("other_windows_follow", async () => {
  await renderSettings();
  expectFolded([]);
  otherWindow(JSON.stringify(["sessions"]));
  await waitFor(() => expect(toggle("Sessions")).toHaveAttribute("aria-expanded", "false"));
  expectFolded(["Sessions"]);

  otherWindow(JSON.stringify(["chat", "fake-unknown", "chat"]));
  await waitFor(() => expectFolded(["Chat"]));

  otherWindow(null);
  await waitFor(() => expectFolded(NAMES));
});

test("a_refused_write_folds_here_only", async () => {
  await renderSettings();
  const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new DOMException("Fake quota", "QuotaExceededError");
  });

  click(toggle("Chat"));
  expect(setItem).toHaveBeenCalled();
  expectFolded(["Chat"]);
  expect(screen.queryByRole("alert")).toBeNull();
  expect(localStorage.getItem(KEY)).toBe("[]");

  click(toggle("Viewers"));
  expectFolded(["Chat", "Viewers"]);

  setItem.mockRestore();
  otherWindow("[]");
  await waitFor(() => expectFolded([]));
});

test("the_categories_are_groups", async () => {
  const { container } = await renderSettings();
  for (const name of NAMES) {
    const group = screen.getByRole("group", { name });
    expect(group).toHaveClass("settings-section");
    expect(group.tagName).toBe("SECTION");
    expect(group.contains(heading(name))).toBe(true);
    expect(group.contains(body(name))).toBe(true);
    const by = group.getAttribute("aria-labelledby") ?? "";
    const label = document.getElementById(by);
    expect(label === heading(name) || heading(name).contains(label)).toBe(true);
  }
  for (const region of within(container).queryAllByRole("region"))
    expect(region.classList.contains("settings-section")).toBe(false);
  for (const name of NAMES) expect(within(container).queryByRole("region", { name })).toBeNull();
});

test("fold_all_and_unfold_all", async () => {
  const { container } = await renderSettings();
  const button = foldAll();
  expect(button).toHaveAccessibleName("Fold all");
  expect(
    button.compareDocumentPosition(heading("Appearance")) & Node.DOCUMENT_POSITION_FOLLOWING,
    "above the first category",
  ).toBeTruthy();
  expect(
    within(container).getAllByRole("button", { name: /^(Fold all|Unfold all)$/ }),
  ).toHaveLength(1);

  click(toggle("Chat"));
  expect(foldAll()).toHaveAccessibleName("Fold all");

  const setItem = vi.spyOn(Storage.prototype, "setItem");
  click(foldAll());
  expectFolded(NAMES);
  expect(stored()).toEqual(IDS);
  expect(keyWrites(setItem)).toHaveLength(1);
  expect(foldAll()).toHaveAccessibleName("Unfold all");

  click(foldAll());
  expectFolded([]);
  expect(stored()).toEqual([]);
  expect(keyWrites(setItem)).toHaveLength(2);
  expect(foldAll()).toHaveAccessibleName("Fold all");

  // All folded one by one reads "Unfold all" too.
  for (const [, name] of CATEGORIES) click(toggle(name));
  expect(foldAll()).toHaveAccessibleName("Unfold all");
  click(toggle("Agents"));
  expect(foldAll()).toHaveAccessibleName("Fold all");
});
