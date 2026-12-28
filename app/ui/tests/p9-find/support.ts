import { getSearchQuery } from "@codemirror/search";
import { act, fireEvent, waitFor, within } from "@testing-library/react";
import { vi } from "vitest";
import type { EditorText } from "../../src/api";
import * as editorApi from "../../src/editor/editorApi";
import { cm, editorText, mount } from "../editor/support";
import { key } from "../helpers/editor";

export const READ_ONLY: Partial<EditorText> = {
  writable: false,
  readOnly: "Fake read-only reason for the find bar",
};

export async function openText(text: string, over: Partial<EditorText> = {}) {
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(text, over));
  await mount({}, { until: text });
}

export const queryFindField = () =>
  within(cm().dom).queryByLabelText<HTMLInputElement>("Find", { selector: "input" });

export const queryReplaceField = () =>
  within(cm().dom).queryByLabelText<HTMLInputElement>("Replace", { selector: "input" });

export function findField(): HTMLInputElement {
  const field = queryFindField();
  if (!field) throw new Error("no find field");
  return field;
}

export function panelOf(field: HTMLElement): HTMLElement {
  const panel = field.closest<HTMLElement>(".cm-panel");
  if (!panel) throw new Error("the find field is not inside an editor panel");
  return panel;
}

export function pressModF(): boolean {
  let handled = false;
  act(() => {
    handled = key(cm(), "f", { mod: true });
  });
  return handled;
}

export async function openFind(): Promise<HTMLInputElement> {
  pressModF();
  return await waitFor(() => findField());
}

export function typeIn(field: HTMLInputElement, value: string) {
  act(() => {
    fireEvent.input(field, { target: { value } });
    fireEvent.change(field, { target: { value } });
  });
}

const KEY_CODES: Record<string, number> = { Enter: 13, Escape: 27 };

export function keyIn(field: HTMLElement, name: "Enter" | "Escape", shift = false) {
  act(() => {
    fireEvent.keyDown(field, {
      key: name,
      code: name,
      keyCode: KEY_CODES[name],
      which: KEY_CODES[name],
      shiftKey: shift,
    });
  });
}

export const query = () => getSearchQuery(cm().state);

export function select(anchor: number, head: number) {
  act(() => {
    cm().dispatch({ selection: { anchor, head } });
  });
}

export function mainRange(): [number, number] {
  const main = cm().state.selection.main;
  return [main.from, main.to];
}

// Enough of the accessible name rules for the panel's own controls.
export function nameOf(el: Element): string {
  const label = el.getAttribute("aria-label")?.trim();
  if (label) return label;
  const by = el.getAttribute("aria-labelledby");
  if (by) {
    const text = by
      .split(/\s+/)
      .map((id) => document.getElementById(id)?.textContent ?? "")
      .join(" ")
      .trim();
    if (text) return text;
  }
  if (el instanceof HTMLInputElement && el.labels && el.labels.length > 0) {
    const text = [...el.labels]
      .map((l) => l.textContent ?? "")
      .join(" ")
      .trim();
    if (text) return text;
  }
  if (el.tagName === "BUTTON" || el.getAttribute("role") === "button") {
    const text = el.textContent?.trim();
    if (text) return text;
  }
  return el.getAttribute("title")?.trim() ?? "";
}
