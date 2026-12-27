import { MASK } from "../limits";
import type { Masked, SettingsEdit } from "../types";
import type { Check } from "./checks";

/** at null: a new entry; replace: write-only text for a masked entry. */
export type Draft = { at: number | null; text: string; replace: boolean };
export type Entry = { k: number; v: string };
/** One list key: its entries as shown, the edits made so far, and an open field. */
export type ListState = { items: Entry[]; ops: SettingsEdit[]; draft: Draft | null };

export const masked = (entry: Entry) => entry.v.includes(MASK);

/** null: the whole list is masked and cannot be edited here. */
export function listOf(value: Masked | undefined): ListState | null {
  if (value === undefined) return { items: [], ops: [], draft: null };
  if (value.kind !== "plain" || !Array.isArray(value.value)) return null;
  const items = value.value.map((v, k) => ({
    k,
    v: typeof v === "string" ? v : JSON.stringify(v),
  }));
  return { items, ops: [], draft: null };
}

const nextKey = (s: ListState) => Math.max(-1, ...s.items.map((i) => i.k)) + 1;

/** The edit an open field stands for: null for none, "bad" when its text fails the check. */
export function draftEdit(path: string[], s: ListState, check: Check): SettingsEdit | null | "bad" {
  const d = s.draft;
  if (d === null || d.text === "") return null;
  if (check(d.text) !== null) return "bad";
  if (d.at === null) return { op: "insert", path, index: s.items.length, value: d.text };
  if (d.replace) return { op: "replaceHidden", path: [...path, String(d.at)], value: d.text };
  return d.text === s.items[d.at]?.v
    ? null
    : { op: "set", path: [...path, String(d.at)], value: d.text };
}

/** Closes the open field, keeping its edit; an unchecked one stays open and stops the action. */
export function settle(path: string[], s: ListState, check: Check): ListState | null {
  const edit = draftEdit(path, s, check);
  if (edit === "bad") return null;
  const d = s.draft;
  if (edit === null || d === null) return { ...s, draft: null };
  const items =
    d.at === null
      ? [...s.items, { k: nextKey(s), v: d.text }]
      : d.replace
        ? s.items
        : s.items.map((item, i) => (i === d.at ? { ...item, v: d.text } : item));
  return { items, ops: [...s.ops, edit], draft: null };
}

export function move(path: string[], s: ListState, from: number, to: number): ListState {
  const items = [...s.items];
  const [item] = items.splice(from, 1);
  if (item) items.splice(to, 0, item);
  return { ...s, items, ops: [...s.ops, { op: "move", path, from, to }] };
}

export function removeAt(path: string[], s: ListState, index: number): ListState {
  return {
    ...s,
    items: s.items.filter((_, i) => i !== index),
    ops: [...s.ops, { op: "removeAt", path, index }],
  };
}
