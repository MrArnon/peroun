import { act, cleanup, fireEvent, render, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Icon } from "../../src/ui/icons";
import { cm, docText, forgetEditors, resetMocks } from "../editor/support";
import {
  findField,
  keyIn,
  mainRange,
  nameOf,
  openFind,
  openText,
  panelOf,
  pressModF,
  query,
  queryFindField,
  queryReplaceField,
  READ_ONLY,
  select,
  typeIn,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

beforeEach(resetMocks);

afterEach(() => {
  cleanup();
  forgetEditors();
});

const THREE = "alpha one alpha two alpha\n";
const ROW_ONE = [
  "Match case",
  "Whole word",
  "Regular expression",
  "Previous match",
  "Next match",
  "Select all matches",
  "Close",
];
const LIBRARY_WORDS = [
  "next",
  "previous",
  "all",
  "match case",
  "regexp",
  "by word",
  "replace",
  "replace all",
];

const SHAPE_ATTRS = ["d", "points", "x1", "y1", "x2", "y2", "cx", "cy", "r", "x", "y"];

function glyph(svg: Element | null): string {
  if (!svg) return "";
  return [...svg.querySelectorAll("*")]
    .map((el) =>
      SHAPE_ATTRS.map((a) => el.getAttribute(a))
        .filter((v) => v !== null)
        .join(" "),
    )
    .filter(Boolean)
    .join("|");
}

function chevronGlyph(): string {
  const { container, unmount } = render(<Icon name="chevron-down" />);
  const shape = glyph(container.querySelector("svg"));
  unmount();
  return shape;
}

const statusOf = (panel: HTMLElement) => within(panel).queryByRole("status");

test("find_bar_is_peroun_s_own", async () => {
  await openText(THREE);
  expect(queryFindField()).toBeNull();
  const field = await openFind();
  const panel = panelOf(field);
  expect(field.closest(".cm-panels-top")).not.toBeNull();
  expect(field.getAttribute("placeholder")).toBe("Find");
  expect(field.hasAttribute("main-field")).toBe(true);
  for (const name of ROW_ONE) {
    expect(within(panel).getByRole("button", { name }), name).toBeInTheDocument();
  }
  const status = statusOf(panel);
  expect(status === null || (status.textContent ?? "").trim() === "").toBe(true);

  const chevron = chevronGlyph();
  expect(chevron).not.toBe("");
  for (const name of ["Previous match", "Next match"]) {
    const icon = within(panel).getByRole("button", { name }).querySelector("svg");
    expect(glyph(icon), name).toBe(chevron);
  }

  const editor = cm().dom;
  expect(
    editor.querySelector(
      'button[name="next"], button[name="prev"], button[name="select"], input[type="checkbox"]',
    ),
  ).toBeNull();
  for (const button of editor.querySelectorAll("button")) {
    expect(LIBRARY_WORDS).not.toContain((button.textContent ?? "").trim());
  }
});

test("mod_f_focuses_the_find_field_with_the_selection", async () => {
  await openText(THREE);
  select(10, 15);
  expect(pressModF()).toBe(true);
  const field = await waitFor(() => findField());
  await waitFor(() => expect(document.activeElement).toBe(field));
  expect(field.value).toBe("alpha");

  act(() => cm().focus());
  await waitFor(() => expect(document.activeElement).toBe(cm().contentDOM));
  select(6, 9);
  expect(pressModF()).toBe(true);
  await waitFor(() => expect(document.activeElement).toBe(findField()));
  expect(findField().value).toBe("one");
});

test("find_bar_keys_match_the_library", async () => {
  await openText(THREE);
  const field = await openFind();
  typeIn(field, "alpha");
  await waitFor(() => expect(query().search).toBe("alpha"));
  select(10, 15);
  act(() => field.focus());

  keyIn(field, "Enter");
  expect(mainRange()).toEqual([20, 25]);
  keyIn(field, "Enter", true);
  expect(mainRange()).toEqual([10, 15]);
  keyIn(field, "Enter", true);
  expect(mainRange()).toEqual([0, 5]);

  act(() => field.focus());
  keyIn(field, "Escape");
  await waitFor(() => expect(queryFindField()).toBeNull());
  expect(document.activeElement).toBe(cm().contentDOM);
  expect(cm().hasFocus).toBe(true);
});

test("toggles_set_the_query", async () => {
  await openText(THREE);
  const field = await openFind();
  typeIn(field, "alpha");
  const panel = panelOf(field);
  const toggles = [
    ["Match case", "caseSensitive"],
    ["Whole word", "wholeWord"],
    ["Regular expression", "regexp"],
  ] as const;
  for (const [name, flag] of toggles) {
    const button = within(panel).getByRole("button", { name });
    expect(button.getAttribute("aria-pressed"), name).toBe("false");
    expect(query()[flag], name).toBe(false);
    act(() => {
      fireEvent.click(button);
    });
    await waitFor(() => expect(query()[flag], name).toBe(true));
    expect(within(panel).getByRole("button", { name }).getAttribute("aria-pressed")).toBe("true");
    expect(query().search).toBe("alpha");
  }
  for (const [name, flag] of toggles) {
    act(() => {
      fireEvent.click(within(panel).getByRole("button", { name }));
    });
    await waitFor(() => expect(query()[flag], name).toBe(false));
    expect(within(panel).getByRole("button", { name }).getAttribute("aria-pressed")).toBe("false");
  }
});

test("match_count_reads_n_of_m", async () => {
  const { matchCount } = await import("../../src/editor/findPanel");
  const { SearchQuery } = await import("@codemirror/search");
  const { EditorSelection, EditorState } = await import("@codemirror/state");
  const alpha = new SearchQuery({ search: "alpha" });
  const second = EditorState.create({ doc: THREE, selection: EditorSelection.single(10, 15) });
  expect(matchCount(second, alpha)).toEqual({ current: 2, total: 3, capped: false });
  const between = EditorState.create({ doc: THREE, selection: EditorSelection.single(7) });
  expect(matchCount(between, alpha)).toEqual({ current: null, total: 3, capped: false });
  expect(matchCount(second, new SearchQuery({ search: "zeta" }))).toEqual({
    current: null,
    total: 0,
    capped: false,
  });
  const many = EditorState.create({ doc: "ab ".repeat(1_200) });
  const ab = new SearchQuery({ search: "ab" });
  expect(matchCount(many, ab)).toMatchObject({ total: 1_000, capped: true });
  expect(matchCount(many, ab, 5)).toMatchObject({ total: 5, capped: true });
  expect(matchCount(second, alpha, 5)).toMatchObject({ total: 3, capped: false });

  await openText(THREE);
  const field = await openFind();
  const panel = panelOf(field);
  select(10, 15);
  typeIn(field, "alpha");
  await waitFor(() => expect(statusOf(panel)).toHaveTextContent(/^2 of 3$/));
  typeIn(field, "zeta");
  await waitFor(() => expect(statusOf(panel)).toHaveTextContent(/^No matches$/));
  typeIn(field, "");
  await waitFor(() => {
    const status = statusOf(panel);
    expect(status === null || (status.textContent ?? "").trim() === "").toBe(true);
  });
  cleanup();
  forgetEditors();

  await openText("ab ".repeat(1_200));
  const big = await openFind();
  typeIn(big, "ab");
  await waitFor(() => expect(statusOf(panelOf(big))).toHaveTextContent("1,000+"));
});

test("replace_row_only_in_edit_mode", async () => {
  await openText(THREE, READ_ONLY);
  expect(cm().state.readOnly).toBe(true);
  const shown = await openFind();
  const readOnlyPanel = panelOf(shown);
  expect(queryReplaceField()).toBeNull();
  expect(within(readOnlyPanel).queryByRole("button", { name: "Replace" })).toBeNull();
  expect(within(readOnlyPanel).queryByRole("button", { name: "Replace all" })).toBeNull();
  cleanup();
  forgetEditors();

  await openText(THREE);
  const field = await openFind();
  const panel = panelOf(field);
  const replace = queryReplaceField();
  expect(replace).not.toBeNull();
  expect(panel.contains(replace)).toBe(true);
  expect(within(panel).getByRole("button", { name: "Replace" })).toBeInTheDocument();
  typeIn(field, "alpha");
  typeIn(replace as HTMLInputElement, "beta");
  await waitFor(() => expect(query()).toMatchObject({ search: "alpha", replace: "beta" }));
  act(() => {
    fireEvent.click(within(panel).getByRole("button", { name: "Replace all" }));
  });
  await waitFor(() => expect(docText()).toBe("beta one beta two beta\n"));
});

test("find_bar_controls_are_named", async () => {
  await openText(THREE);
  const field = await openFind();
  typeIn(field, "alpha");
  const panel = panelOf(field);
  const controls = panel.querySelectorAll(
    "button, input, select, textarea, [role='button'], [role='checkbox'], [role='switch']",
  );
  expect(controls.length).toBeGreaterThanOrEqual(ROW_ONE.length + 4);
  for (const control of controls) {
    expect(nameOf(control), control.outerHTML).not.toBe("");
  }
  for (const name of [...ROW_ONE, "Replace", "Replace all"]) {
    expect(within(panel).getAllByRole("button", { name }), name).toHaveLength(1);
  }
  expect(within(panel).getByLabelText("Find", { selector: "input" })).toBeInTheDocument();
  expect(within(panel).getByLabelText("Replace", { selector: "input" })).toBeInTheDocument();
  for (const name of ["Match case", "Whole word", "Regular expression"]) {
    const toggle = within(panel).getByRole("button", { name });
    expect(["true", "false"], name).toContain(toggle.getAttribute("aria-pressed"));
  }
  expect(within(panel).getByRole("status")).toBeInTheDocument();
});
