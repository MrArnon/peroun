import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import * as limits from "../src/claude/limits.js";

const SIDECAR_LIMITS: Record<string, number> = {
  SETTINGS_LATE_MS: 120_000,
  PENDING_APPLY_MAX_MS: 30_000,
};

const spec = readFileSync(
  new URL("../../docs/specs/2027-01-04-release-1-0.md", import.meta.url),
  "utf8",
);

// The constants of the Limits table's rows marked "(sidecar)".
const sidecarNamesInSpec = (): string[] => {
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
    if (!last.includes("(sidecar)")) continue;
    for (const m of last.matchAll(/`([A-Z][A-Z0-9_]+)`/g)) names.push(m[1] as string);
  }
  return names;
};

test("release_limits_match_the_spec", () => {
  expect(new Set(sidecarNamesInSpec())).toEqual(new Set(Object.keys(SIDECAR_LIMITS)));
  const actual = limits as unknown as Record<string, unknown>;
  for (const [name, value] of Object.entries(SIDECAR_LIMITS)) {
    expect(actual[name], `claude/limits.ts exports ${name}`).toBe(value);
  }
});
