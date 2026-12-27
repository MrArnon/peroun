import {
  ENV_NAME_PATTERN,
  MASK,
  MAX_COMMAND_CHARS,
  MAX_ENV_VALUE_CHARS,
  MAX_PATH_CHARS,
  MAX_RULE_CHARS,
  MODEL_PATTERN,
  NAME_PATTERN,
} from "../limits";
import type { ItemKind, Level, Masked, SettingsView } from "../types";

// The core's limit for a new command's folders, which limits.ts does not mirror.
export const MAX_NEW_DEPTH = 3;
export const TEXT_FULL = "Type the value in full";

export type Check = (text: string) => string | null;

const all =
  (...checks: Check[]): Check =>
  (text) => {
    for (const check of checks) {
      const error = check(text);
      if (error !== null) return error;
    }
    return null;
  };
const chars =
  (max: number): Check =>
  (text) =>
    text.length > max ? `At most ${max.toLocaleString("en-US")} characters` : null;
const noMask: Check = (text) => (text.includes(MASK) ? TEXT_FULL : null);
const absolute = (path: string) =>
  path.startsWith("/") || path.startsWith("\\\\") || /^[A-Za-z]:[\\/]/.test(path);

export const checkRule = all(noMask, chars(MAX_RULE_CHARS));
export const checkFolder = all(noMask, chars(MAX_PATH_CHARS), (t) =>
  absolute(t) ? null : "Type an absolute path",
);
export const checkValue = all(noMask, chars(MAX_ENV_VALUE_CHARS));
export const checkCommand = all(noMask, chars(MAX_COMMAND_CHARS));
export const checkModel = all(noMask, (t) =>
  MODEL_PATTERN.test(t) ? null : "Use up to 200 letters, digits and . _ : / @ [ ] -",
);
export const checkEnvName: Check = (t) =>
  ENV_NAME_PATTERN.test(t) ? null : "Start with a letter or _, then letters, digits or _";

export const checkNewName =
  (kind: ItemKind): Check =>
  (text) => {
    const parts = text.split("/");
    if (parts.length > (kind === "command" ? MAX_NEW_DEPTH + 1 : 1)) {
      return kind === "command" ? `At most ${MAX_NEW_DEPTH} folders` : "Type a name without /";
    }
    return parts.every((p) => NAME_PATTERN.test(p))
      ? null
      : "Use lowercase letters, digits and -, starting with a letter or digit";
  };

/** A plain string holding the mask is shown as the core masked it. */
const unmasked = (value: unknown): Masked =>
  typeof value === "string" && value.includes(MASK)
    ? value === MASK
      ? { kind: "hidden" }
      : { kind: "partly", text: value }
    : { kind: "plain", value };

/** The value at a key path, from its own row or from inside a row above it. */
export function valueAt(view: SettingsView, keys: string[]): Masked | undefined {
  for (let n = keys.length; n > 0; n--) {
    const row = view.rows.find((r) => r.path === keys.slice(0, n).join("."));
    if (!row) continue;
    if (row.value.kind !== "plain") return n === keys.length ? row.value : { kind: "hidden" };
    let value = row.value.value;
    for (const key of keys.slice(n)) {
      if (typeof value !== "object" || value === null || !(key in value)) return undefined;
      value = (value as Record<string, unknown>)[key];
    }
    return unmasked(value);
  }
  return undefined;
}

/** The members of an object key, whether the core gave one row per member or one for all. */
export function membersOf(view: SettingsView, key: string): [string, Masked][] {
  const whole = valueAt(view, [key]);
  if (whole?.kind === "plain" && typeof whole.value === "object" && whole.value !== null) {
    return Object.entries(whole.value).map(([k, v]) => [k, unmasked(v)]);
  }
  const prefix = `${key}.`;
  return view.rows
    .filter((r) => r.path.startsWith(prefix))
    .map((r) => [r.path.slice(prefix.length), r.value]);
}

export const isSet = (view: SettingsView, key: string) =>
  view.rows.some((r) => r.path === key || r.path.startsWith(`${key}.`));

/** The levels a form may write, the asked one first. */
export const ordered = (levels: Level[], first: Level) =>
  levels.includes(first) ? [first, ...levels.filter((l) => l !== first)] : levels;
