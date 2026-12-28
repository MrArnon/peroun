// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import SearchPanel from "../../src/search/SearchPanel";
import { type Declaration, last, matched, parseCss } from "./cssRules";

vi.mock("../../src/editor/editorApi", async (orig) => ({
  ...(await orig<typeof import("../../src/editor/editorApi")>()),
  filesSearch: vi.fn(),
}));

const INCLUDE = "Files to include";

const rules = parseCss(
  readFileSync(new URL("../../src/search/search.css", import.meta.url), "utf8"),
);

function grows(decls: Declaration[]): boolean {
  const value = last(decls, ["flex", "flex-grow"]);
  if (value === undefined || value === "none" || value === "initial") return false;
  if (value === "auto") return true;
  const grow = Number.parseFloat(value.split(" ")[0]);
  return Number.isFinite(grow) && grow > 0;
}

function mount() {
  render(<SearchPanel folder="/fake/repo" openFile={vi.fn()} visible />);
  const include = screen.getByRole("textbox", { name: INCLUDE }) as HTMLInputElement;
  const boxes = [...screen.queryAllByRole("searchbox"), ...screen.queryAllByRole("textbox")];
  const search = boxes.find((b) => b !== include);
  if (!search) throw new Error("no search field");
  return { include, search };
}

afterEach(cleanup);

test("include_field_is_one_line_and_empty", () => {
  const { include, search } = mount();
  expect(include.tagName).toBe("INPUT");
  expect(include.type).toBe("text");
  expect(include.value).toBe("");
  expect(grows(matched(rules, include)), "the include field does not grow").toBe(false);

  const growRule = rules.find((r) => r.selectors.includes(".search-head input"));
  expect(growRule, "the grow rule is .search-head input").toBeDefined();
  expect(grows(growRule?.declarations ?? [])).toBe(true);
  expect(search.matches(".search-head input")).toBe(true);
  expect(include.matches(".search-head input")).toBe(false);
  expect(grows(matched(rules, search)), "the search box still grows").toBe(true);
});

test("include_placeholder_is_an_example", () => {
  const { include } = mount();
  expect(include.placeholder).toBe("e.g. src/**/*.ts");
  const label = screen.getByText(INCLUDE);
  expect(label.compareDocumentPosition(include) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});
