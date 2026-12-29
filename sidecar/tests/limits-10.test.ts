import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import * as limits from "../src/acp/limits.js";
import * as types from "../src/acp/types.js";

const LIMITS: Record<string, number> = {
  MAX_AUTH_ARGS: 32,
  MAX_AUTH_ARG_CHARS: 4_096,
  MAX_AUTH_ENV: 64,
};
const TIMEOUTS: Record<string, number> = {
  AUTH_STATUS_TIMEOUT_MS: 30_000,
  LOGOUT_TIMEOUT_MS: 30_000,
};

const spec = readFileSync(
  new URL("../../docs/specs/2027-01-05-release-1-1.md", import.meta.url),
  "utf8",
);

// The constants of the Limits table's rows whose home is in the sidecar.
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
    if (!last.includes("sidecar/")) continue;
    for (const m of last.matchAll(/`([A-Z][A-Z0-9_]+)`/g)) names.push(m[1] as string);
  }
  return names;
};

test("release_limits_match_the_spec", () => {
  expect(new Set(sidecarNamesInSpec())).toEqual(
    new Set([...Object.keys(LIMITS), ...Object.keys(TIMEOUTS)]),
  );
  const fromLimits = limits as unknown as Record<string, unknown>;
  for (const [name, value] of Object.entries(LIMITS)) {
    expect(fromLimits[name], `acp/limits.ts exports ${name}`).toBe(value);
  }
  const fromTypes = types as unknown as Record<string, unknown>;
  for (const [name, value] of Object.entries(TIMEOUTS)) {
    expect(fromTypes[name], `acp/types.ts exports ${name}`).toBe(value);
  }
});
