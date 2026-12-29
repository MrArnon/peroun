import { expect, test } from "vitest";
import { read, SRC, sources } from "./source";

const UI_LIMITS: Record<string, number> = {
  STEP_NOTE_MS: 2_000,
  STEP_STATUS_MS: 8_000,
  HIDDEN_SESSIONS_MAX: 5_000,
  TERMINAL_PARK_MS: 10_000,
  TERMINAL_DROP_MAX: 20,
  MCP_RECHECK_MS: 30_000,
  MCP_READY_RECHECK_MS: 3_000,
  MCP_RECHECK_SESSIONS: 8,
  MCP_NAMES_SHOWN: 3,
  COMPOSER_TIGHT_PX: 300,
  COMPOSER_ROW_MIN_PX: 180,
};

// Core limits the page mirrors (spec, Limits; the lanes' Interfaces).
const MIRRORED: Record<string, number> = {
  COMMIT_MESSAGE_MAX: 65_536,
  MAX_NAME_BYTES: 255,
  SESSION_FOLDERS_MAX: 2_000,
};

const spec = read("docs/specs/2027-01-05-release-1-1.md");

const uiNamesInSpec = (): string[] => {
  const start = spec.indexOf("\n### Limits\n");
  expect(start, "the spec has a Limits section").toBeGreaterThan(-1);
  const rest = spec.slice(start + 1);
  const section = rest.slice(0, rest.search(/\n##+ /));
  const names: string[] = [];
  for (const line of section.split("\n")) {
    if (!line.startsWith("| ") || line.startsWith("| What") || line.startsWith("| ---")) continue;
    const last =
      line
        .trim()
        .replace(/^\||\|$/g, "")
        .split("|")
        .pop() ?? "";
    if (!last.includes("(UI)")) continue;
    for (const m of last.matchAll(/`([A-Z][A-Z0-9_]+)`/g)) names.push(m[1] as string);
  }
  return names;
};

// Where each constant is exported: beside the lazy code that reads it, or in releaseLimits.ts.
const homes = (): Map<string, string[]> => {
  const found = new Map<string, string[]>();
  for (const rel of sources()) {
    const text = read(`app/ui/src/${rel}`);
    for (const m of text.matchAll(/export\s+const\s+([A-Z][A-Z0-9_]+)\s*(?::[^=]+)?=/g)) {
      const list = found.get(m[1] as string) ?? [];
      list.push(rel);
      found.set(m[1] as string, list);
    }
  }
  return found;
};

test("release_limits_match_the_spec", async () => {
  expect(new Set(uiNamesInSpec())).toEqual(new Set(Object.keys(UI_LIMITS)));
  const where = homes();
  for (const [name, value] of Object.entries({ ...UI_LIMITS, ...MIRRORED })) {
    const files = where.get(name) ?? [];
    expect(files, `${name} is exported once`).toHaveLength(1);
    const module = (await import(/* @vite-ignore */ `${SRC}${files[0]}`)) as Record<
      string,
      unknown
    >;
    expect(module[name], `${files[0]} exports ${name}`).toBe(value);
  }
});
