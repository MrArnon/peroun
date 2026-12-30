import { screen } from "@testing-library/react";
import { vi } from "vitest";

export const KEPT_KEY = "peroun.hiddenOtherFolders";
export const GROUPS_KEY = "peroun.hiddenGroups";
export const HINT = "To hide a repository, open the options menu on its group in the sidebar.";
export const REFUSED = "Peroun could not save this change.";
export const SHOW_ALL = "Show all sessions of Other folders";
export const SHOW_GROUP = "Show Other folders";

const ids = (key: string): string[] | null => {
  const raw = localStorage.getItem(key);
  if (raw === null) return null;
  const parsed: unknown = JSON.parse(raw);
  return Array.isArray(parsed)
    ? parsed.map((e) => (typeof e === "string" ? e : String((e as { id?: unknown }).id)))
    : [];
};

export const keptIds = (): string[] => ids(KEPT_KEY) ?? [];
export const keptCleared = () => {
  const kept = ids(KEPT_KEY);
  return kept === null || kept.length === 0;
};

export const store = (key: string, value: readonly string[]) =>
  localStorage.setItem(key, JSON.stringify(value));

export const fillers = (n: number, tag = "kept") =>
  Array.from({ length: n }, (_, i) => `fake-${tag}-${String(i).padStart(4, "0")}`);

const flat = (text: string | null | undefined) => (text ?? "").replace(/\s+/g, " ").trim();

// The innermost element whose text holds `text`, however the line splits it into elements.
export const queryLine = (text: string): HTMLElement | null => {
  const found = screen.queryAllByText((_content, el) => {
    if (!el || !flat(el.textContent).includes(text)) return false;
    return Array.from(el.children).every((child) => !flat(child.textContent).includes(text));
  });
  return found[0] ?? null;
};

export const line = (text: string): HTMLElement => {
  const el = queryLine(text);
  if (!el) throw new Error(`no line reads "${text}"`);
  return el;
};

// Counts every write (set or remove) per key while it runs.
export const countWrites = () => {
  const writes = new Map<string, number>();
  const set = Storage.prototype.setItem;
  const remove = Storage.prototype.removeItem;
  const bump = (key: string) => writes.set(key, (writes.get(key) ?? 0) + 1);
  const setSpy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (
    this: Storage,
    key: string,
    value: string,
  ) {
    bump(key);
    set.call(this, key, value);
  });
  const removeSpy = vi.spyOn(Storage.prototype, "removeItem").mockImplementation(function (
    this: Storage,
    key: string,
  ) {
    bump(key);
    remove.call(this, key);
  });
  return {
    of: (key: string) => writes.get(key) ?? 0,
    reset: () => writes.clear(),
    restore: () => {
      setSpy.mockRestore();
      removeSpy.mockRestore();
    },
  };
};
