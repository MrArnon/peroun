import { afterEach, expect, test, vi } from "vitest";
import { type Action, actionFor, shortcutLabel } from "../../src/keyboard";

type Platform = "mac" | "other";
type Mods = Partial<Record<"metaKey" | "ctrlKey" | "shiftKey" | "altKey", boolean>>;

const ev = (key: string, code: string, mods: Mods = {}) => ({
  key,
  code,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...mods,
});

const label = (action: Action, platform: Platform) => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue(platform === "mac" ? "MacIntel" : "Win32");
  return (shortcutLabel as unknown as (a: Action, p: Platform) => string)(action, platform);
};

afterEach(() => {
  vi.restoreAllMocks();
});

test("new_actions_on_mac", () => {
  const expected: [ReturnType<typeof ev>, Action][] = [
    [ev("Tab", "Tab", { ctrlKey: true }), "nextSession"],
    [ev("Tab", "Tab", { ctrlKey: true, shiftKey: true }), "previousSession"],
    [ev("T", "KeyT", { metaKey: true, shiftKey: true }), "reopenTab"],
    [ev("l", "KeyL", { metaKey: true }), "focusMessage"],
    [ev("`", "Backquote", { ctrlKey: true }), "newTerminal"],
  ];
  for (const [e, action] of expected) expect(actionFor(e, "mac"), action).toBe(action);

  expect(actionFor(ev("Tab", "Tab", { metaKey: true }), "mac")).toBeNull();
  expect(actionFor(ev("Tab", "Tab", { ctrlKey: true, altKey: true }), "mac")).toBeNull();
  expect(actionFor(ev("L", "KeyL", { metaKey: true, shiftKey: true }), "mac")).toBeNull();
});

test("new_actions_elsewhere", () => {
  const expected: [ReturnType<typeof ev>, Action][] = [
    [ev("Tab", "Tab", { ctrlKey: true }), "nextSession"],
    [ev("Tab", "Tab", { ctrlKey: true, shiftKey: true }), "previousSession"],
    [ev("T", "KeyT", { ctrlKey: true, shiftKey: true }), "reopenTab"],
    [ev("l", "KeyL", { ctrlKey: true }), "focusMessage"],
    [ev("`", "Backquote", { ctrlKey: true }), "newTerminal"],
  ];
  for (const [e, action] of expected) expect(actionFor(e, "other"), action).toBe(action);

  expect(actionFor(ev("Tab", "Tab", { ctrlKey: true, altKey: true }), "other")).toBeNull();
});

test("layouts", () => {
  expect(actionFor(ev("Е", "KeyT", { ctrlKey: true, shiftKey: true }), "other")).toBe("reopenTab");
  expect(actionFor(ev("Е", "KeyT", { metaKey: true, shiftKey: true }), "mac")).toBe("reopenTab");
  expect(actionFor(ev("ё", "Backquote", { ctrlKey: true }), "other")).toBe("newTerminal");
  expect(actionFor(ev("ё", "Backquote", { ctrlKey: true }), "mac")).toBe("newTerminal");
});

test("old_rules_hold", () => {
  const primary: [Platform, Mods][] = [
    ["mac", { metaKey: true }],
    ["other", { ctrlKey: true }],
  ];
  for (const [platform, mod] of primary) {
    expect(actionFor(ev("n", "KeyN", mod), platform)).toBe("newSession");
    expect(actionFor(ev("w", "KeyW", mod), platform)).toBe("closeTab");
    expect(actionFor(ev("1", "Digit1", mod), platform)).toBe("focusPane1");
    expect(actionFor(ev("N", "KeyN", { ...mod, shiftKey: true }), platform)).toBeNull();
  }
});

test("labels", () => {
  const expected: [Action, string, string][] = [
    ["nextSession", "⌃Tab", "Ctrl+Tab"],
    ["previousSession", "⌃⇧Tab", "Ctrl+Shift+Tab"],
    ["reopenTab", "⌘⇧T", "Ctrl+Shift+T"],
    ["focusMessage", "⌘L", "Ctrl+L"],
    ["newTerminal", "⌃`", "Ctrl+`"],
  ];
  for (const [action, mac, other] of expected) {
    expect(label(action, "mac"), action).toBe(mac);
    expect(label(action, "other"), action).toBe(other);
  }
});
