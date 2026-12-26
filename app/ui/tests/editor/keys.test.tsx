import { EditorView } from "@codemirror/view";
import { act, cleanup, fireEvent, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { COMMENT_MARKS } from "../../src/editor/comments";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import { APP_KEYS, editorKeymap } from "../../src/editor/keys";
import { key } from "../helpers/editor";
import {
  cm,
  docText,
  editorText,
  fakeFile,
  forgetEditors,
  mount,
  PATH,
  resetMocks,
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

const open = (text: string) => vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(text));
const press = (name: string, mods?: Parameters<typeof key>[2]) => {
  let handled = false;
  act(() => {
    handled = key(cm(), name, mods);
  });
  return handled;
};
const keydown = (init: KeyboardEventInit, altGraph = false) => {
  const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  if (altGraph) {
    Object.defineProperty(event, "getModifierState", {
      value: (name: string) => name === "AltGraph",
    });
  }
  act(() => {
    cm().contentDOM.dispatchEvent(event);
  });
  return event;
};
const names = (platform: "mac" | "other") =>
  editorKeymap(platform).flatMap((b) => [b.key, b.mac, b.win, b.linux].filter(Boolean));

test("mod_click_does_not_add_a_cursor", async () => {
  open("a\nb\n");
  await mount({}, { until: "a\nb\n" });
  const facet = cm().state.facet(EditorView.clickAddsSelectionRange);
  expect(facet.length).toBeGreaterThan(0);
  const adds = (init: MouseEventInit) => facet[0](new MouseEvent("mousedown", init));
  expect(adds({ metaKey: true })).toBe(false);
  expect(adds({ ctrlKey: true })).toBe(false);
  expect(adds({ altKey: true })).toBe(true);
});

test("altgr_text_is_typed_not_bound", async () => {
  open("x = 1\n");
  await mount(
    { file: fakeFile({ name: "sample.py", path: "/fake/project/sample.py", language: "py" }) },
    { until: "x = 1\n" },
  );
  act(() => cm().dispatch({ selection: { anchor: 0 } }));
  for (const init of [
    { key: "/", code: "Slash", ctrlKey: true, altKey: true },
    { key: "g", code: "KeyG", ctrlKey: true, altKey: true },
    { key: "/", code: "Slash", ctrlKey: true },
    { key: "Tab", code: "Tab" },
  ]) {
    const event = keydown(init, true);
    expect(event.defaultPrevented, init.key).toBe(false);
  }
  expect(docText()).toBe("x = 1\n");
  expect(document.querySelector(".cm-goto-line")).toBeNull();
  expect(dirty.isDirty("/fake/project/sample.py")).toBe(false);

  expect(keydown({ key: "/", code: "Slash", ctrlKey: true }).defaultPrevented).toBe(true);
  expect(docText()).toBe("# x = 1\n");
});

test("app_keys_win", async () => {
  expect(APP_KEYS).toContain("Mod-l");
  expect(APP_KEYS).toContain("Mod-i");
  for (const platform of ["mac", "other"] as const) {
    const bound = names(platform);
    expect(bound, platform).not.toContain("Mod-l");
    expect(bound, platform).not.toContain("Mod-i");
    expect(bound, platform).not.toContain("Mod-Alt-g");
    expect(bound, platform).not.toContain("Mod-s");
    expect(bound, platform).toContain("Mod-/");
    expect(bound, platform).toContain("F3");
    expect(bound, platform).toContain("Tab");
  }
  expect(names("other")).not.toContain("Mod-g");
  expect(names("mac")).not.toContain("Shift-Alt-m");

  open("alpha beta\n");
  await mount({}, { until: "alpha beta\n" });
  act(() => cm().dispatch({ selection: { anchor: 2, head: 4 } }));
  const before = cm().state.selection.main;
  expect(press("l", { mod: true })).toBe(false);
  expect(press("i", { mod: true })).toBe(false);
  expect(keydown({ key: "l", code: "KeyL", ctrlKey: true }).defaultPrevented).toBe(false);
  const after = cm().state.selection.main;
  expect([after.anchor, after.head]).toEqual([before.anchor, before.head]);
  expect(docText()).toBe("alpha beta\n");
});

test("go_to_line_with_ctrl_g", async () => {
  for (const platform of ["mac", "other"] as const) {
    expect(
      editorKeymap(platform).some((b) => b.key === "Ctrl-g" || b.mac === "Ctrl-g"),
      platform,
    ).toBe(true);
  }
  open("one\ntwo\nthree\n");
  await mount({}, { until: "one\ntwo\nthree\n" });
  expect(document.querySelector(".cm-goto-line")).toBeNull();
  expect(press("g", { ctrl: true })).toBe(true);
  await waitFor(() => expect(document.querySelector(".cm-goto-line")).not.toBeNull());
});

test("find_and_replace_panel", async () => {
  open("alpha one alpha\n");
  await mount({}, { until: "alpha one alpha\n" });
  expect(press("f", { mod: true })).toBe(true);
  const panel = await waitFor(() => {
    const found = document.querySelector<HTMLElement>(".cm-search");
    expect(found).not.toBeNull();
    return found as HTMLElement;
  });
  const search = panel.querySelector<HTMLInputElement>('input[name="search"]');
  const replace = panel.querySelector<HTMLInputElement>('input[name="replace"]');
  expect(search).not.toBeNull();
  expect(replace).not.toBeNull();
  act(() => {
    fireEvent.change(search as HTMLInputElement, { target: { value: "alpha" } });
    fireEvent.change(replace as HTMLInputElement, { target: { value: "beta" } });
  });
  const replaceAll = panel.querySelector<HTMLButtonElement>('button[name="replaceAll"]');
  expect(replaceAll).not.toBeNull();
  act(() => {
    fireEvent.click(replaceAll as HTMLButtonElement);
  });
  expect(docText()).toBe("beta one beta\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  expect(dirty.setDirty).toHaveBeenCalledWith(PATH, true);
});

test("comment_toggle_uses_the_language_marks", async () => {
  expect(Object.keys(COMMENT_MARKS)).toHaveLength(28);
  expect(COMMENT_MARKS.python?.line).toBe("#");
  expect(COMMENT_MARKS.typescript).toEqual({ line: "//", block: { open: "/*", close: "*/" } });
  expect(COMMENT_MARKS.markup?.line).toBeUndefined();
  expect(COMMENT_MARKS.markup?.block).toEqual({ open: "<!--", close: "-->" });
  expect(COMMENT_MARKS.json?.line).toBeUndefined();
  expect(COMMENT_MARKS.json?.block).toBeUndefined();

  const python = "/fake/project/sample.py";
  open("x = 1\n");
  await mount(
    { file: fakeFile({ name: "sample.py", path: python, language: "py" }) },
    { until: "x = 1\n" },
  );
  act(() => cm().dispatch({ selection: { anchor: 0 } }));
  expect(press("/", { mod: true })).toBe(true);
  expect(docText()).toBe("# x = 1\n");
  cleanup();
  forgetEditors();
  dirty.drop(python);

  open("let x = 1;\n");
  await mount({}, { until: "let x = 1;\n" });
  act(() => cm().dispatch({ selection: { anchor: 0 } }));
  expect(press("/", { mod: true })).toBe(true);
  expect(docText()).toBe("// let x = 1;\n");
});
