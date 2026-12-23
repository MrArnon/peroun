import { expect, test } from "vitest";
import { type Action, actionFor } from "../../src/keyboard";

type Mods = Partial<Record<"metaKey" | "ctrlKey" | "shiftKey" | "altKey", boolean>>;

const ev = (key: string, mods: Mods = {}) => ({
  key,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...mods,
});

test("mac_uses_meta_other_uses_ctrl", () => {
  expect(actionFor(ev("n", { metaKey: true }), "mac")).toBe("newSession");
  expect(actionFor(ev("n", { ctrlKey: true }), "mac")).toBeNull();
  expect(actionFor(ev("n", { ctrlKey: true }), "other")).toBe("newSession");
  expect(actionFor(ev("n", { metaKey: true }), "other")).toBeNull();
});

test("plain_keys_never_act", () => {
  for (const key of ["n", "k", "\\", "w", "1", "2", "3", "4", "b", "Enter", "a", "Escape"]) {
    expect(actionFor(ev(key), "mac")).toBeNull();
    expect(actionFor(ev(key), "other")).toBeNull();
    expect(actionFor(ev(key, { shiftKey: true }), "mac")).toBeNull();
    expect(actionFor(ev(key, { altKey: true }), "other")).toBeNull();
  }
  expect(actionFor(ev("x", { metaKey: true }), "mac")).toBeNull();
  expect(actionFor(ev("5", { ctrlKey: true }), "other")).toBeNull();
  expect(actionFor(ev("0", { metaKey: true }), "mac")).toBeNull();
});

test("all_actions_mapped", () => {
  const expected: [string, Action][] = [
    ["n", "newSession"],
    ["k", "focusSearch"],
    ["\\", "split"],
    ["w", "closeTab"],
    ["1", "focusPane1"],
    ["2", "focusPane2"],
    ["3", "focusPane3"],
    ["4", "focusPane4"],
    ["b", "toggleSidebar"],
  ];
  for (const [key, action] of expected) {
    expect(actionFor(ev(key, { metaKey: true }), "mac")).toBe(action);
    expect(actionFor(ev(key, { ctrlKey: true }), "other")).toBe(action);
  }
  expect(new Set(expected.map(([, a]) => a)).size).toBe(9);
});
