import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

const HIDDEN_KEY = "peroun.hiddenGroups";
const MODE_KEY = "peroun.defaultMode";
const HINT = "To hide a repository, open the options menu on its group in the sidebar.";
const MODE_HINT =
  "New and resumed sessions start in this mode. If it is not available, the session starts in the mode from your agent settings and says why.";
const COLLAPSE_LABEL = "Collapse repository groups by default";

const renderSettings = async () => {
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  const { container } = render(<SettingsView />);
  return container;
};

const headingLevel = (el: Element): number | null => {
  const tag = /^H([1-6])$/.exec(el.tagName);
  if (tag) return Number(tag[1]);
  if (el.getAttribute("role") === "heading") return Number(el.getAttribute("aria-level") ?? 2);
  return null;
};

// Everything from the "Sessions" heading up to the next heading of the same or a higher level.
const sessionsSection = (root: HTMLElement) => {
  const heading = within(root).getByRole("heading", { name: "Sessions" });
  const level = headingLevel(heading) ?? 6;
  const elements: Element[] = [];
  const texts: string[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
  let inside = false;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node === heading) inside = true;
    if (!inside) continue;
    if (node instanceof Element) {
      const other = headingLevel(node);
      if (node !== heading && other !== null && other <= level) break;
      elements.push(node);
      for (const attr of ["title", "aria-label", "placeholder"]) {
        const value = node.getAttribute(attr);
        if (value) texts.push(value);
      }
    } else if (node.nodeValue) {
      texts.push(node.nodeValue);
    }
  }
  return { elements, text: texts.join(" ") };
};

const hasList = (elements: Element[]) =>
  elements.some((el) => el.tagName === "UL" || el.tagName === "OL" || el.matches("[role='list']"));

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("hint_line_when_nothing_is_hidden", async () => {
  for (const stored of [null, "[]"]) {
    localStorage.clear();
    if (stored !== null) localStorage.setItem(HIDDEN_KEY, stored);
    const root = await renderSettings();
    const view = within(root);

    expect(view.queryByRole("heading", { name: "Hidden repositories" })).not.toBeInTheDocument();
    expect(view.queryByText("No repositories are hidden.")).not.toBeInTheDocument();
    const hint = view.getByText(HINT);
    expect(hint.tagName).toBe("P");
    expect(hint).toHaveClass("settings-hint");
    expect(view.getAllByText(HINT)).toHaveLength(1);

    const section = sessionsSection(root);
    expect(section.elements).toContain(hint);
    expect(hasList(section.elements)).toBe(false);
    expect(view.queryAllByRole("button", { name: /^Show / })).toHaveLength(0);
    cleanup();
  }
});

test("heading_and_list_when_something_is_hidden", async () => {
  localStorage.setItem(HIDDEN_KEY, JSON.stringify(["alpha"]));
  const root = await renderSettings();
  const view = within(root);

  expect(view.getByRole("heading", { name: "Hidden repositories", level: 4 })).toBeInTheDocument();
  const show = view.getByRole("button", { name: "Show alpha" });
  expect(view.queryByText(HINT)).not.toBeInTheDocument();

  show.focus();
  fireEvent.click(show);

  await waitFor(() =>
    expect(view.queryByRole("heading", { name: "Hidden repositories" })).not.toBeInTheDocument(),
  );
  expect(view.queryByRole("button", { name: "Show alpha" })).not.toBeInTheDocument();
  const hint = view.getByText(HINT);
  expect(hint).toHaveClass("settings-hint");
  expect(hasList(sessionsSection(root).elements)).toBe(false);
  expect(JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? "[]")).not.toContain("alpha");

  const collapse = view.getByRole("checkbox", { name: COLLAPSE_LABEL });
  await waitFor(() => expect(collapse).toHaveFocus());
  expect(document.activeElement).not.toBe(document.body);
});

test("default_mode_wording_names_no_product", async () => {
  localStorage.setItem(MODE_KEY, "settings");
  const root = await renderSettings();
  const view = within(root);

  const select = view.getByRole("combobox", {
    name: "Default mode for new sessions",
  }) as HTMLSelectElement;
  const options = Array.from(select.options).map((o) => [o.textContent, o.value]);
  expect(options).toContainEqual(["Use my agent settings", "settings"]);
  expect(options[options.length - 1]).toEqual(["Use my agent settings", "settings"]);
  expect(select.value).toBe("settings");

  expect(view.getByText(MODE_HINT)).toBeInTheDocument();

  const section = sessionsSection(root);
  expect(section.elements).toContain(select);
  expect(section.text).not.toMatch(/Claude/);
});
