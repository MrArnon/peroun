import { expect, test, vi } from "vitest";
import { read, SRC, sources } from "../interfaces-10/source";

vi.mock("../../src/api");

// The UI rows of the spec's Limits that releaseLimits.ts holds.
const RELEASE_LIMITS: Record<string, number> = {
  ACCOUNT_STATUS_POLL_MS: 5_000,
  ACCOUNT_CODE_MIN: 8,
  ACCOUNT_CODE_MAX: 512,
  MCP_AUTH_RETRY_MS: 30_000,
  MCP_AUTH_TICK_MS: 120_000,
  ACTIVITY_VIEWS_MAX: 6,
};

// UI limits the spec keeps from 1.1.0.
const KEPT: Record<string, number> = {
  MCP_RECHECK_SESSIONS: 8,
  HIDDEN_SESSIONS_MAX: 5_000,
};

const limitsSection = (): string => {
  const spec = read("docs/specs/2027-01-12-release-1-1-1.md");
  const start = spec.indexOf("\n## Limits\n");
  expect(start, "the spec has a Limits section").toBeGreaterThan(-1);
  const rest = spec.slice(start + 1);
  return rest.slice(0, rest.indexOf("\n## ", 1));
};

const homes = (): Map<string, string[]> => {
  const found = new Map<string, string[]>();
  for (const rel of sources()) {
    const text = read(`app/ui/src/${rel}`);
    for (const m of text.matchAll(/export\s+(?:const|let)\s+([A-Z][A-Z0-9_]+)\s*(?::[^=]+)?=/g)) {
      const list = found.get(m[1] as string) ?? [];
      list.push(rel);
      found.set(m[1] as string, list);
    }
  }
  return found;
};

test("release_1_1_1_limits_match_the_spec", async () => {
  const section = limitsSection();
  for (const name of [...Object.keys(RELEASE_LIMITS), ...Object.keys(KEPT)]) {
    expect(section, `${name} is a row of the spec's Limits`).toContain(`\`${name}\``);
  }
  const limits = (await import("../../src/releaseLimits")) as unknown as Record<string, unknown>;
  for (const [name, value] of Object.entries(RELEASE_LIMITS)) {
    expect(limits[name], `releaseLimits.ts exports ${name}`).toBe(value);
  }
  const where = homes();
  for (const name of Object.keys(RELEASE_LIMITS)) {
    expect(where.get(name), `${name} is exported once`).toEqual(["releaseLimits.ts"]);
  }
  for (const [name, value] of Object.entries(KEPT)) {
    const files = where.get(name) ?? [];
    expect(files, `${name} is exported once`).toHaveLength(1);
    const module = (await import(/* @vite-ignore */ `${SRC}${files[0]}`)) as Record<
      string,
      unknown
    >;
    expect(module[name], `${files[0]} exports ${name}`).toBe(value);
  }
});

test("release_1_1_1_limits_match_the_spec: the automatic reconnects are on", async () => {
  expect(limitsSection()).toContain("`AUTO_AUTH_RECONNECT`");
  const recheck = (await import("../../src/workspace/mcpRecheck")) as unknown as Record<
    string,
    unknown
  >;
  expect(recheck.AUTO_AUTH_RECONNECT).toBe(true);
});

test("release_1_1_1_limits_match_the_spec: the plain login's choice", async () => {
  const types = (await import("../../src/agent-types")) as unknown as Record<string, unknown>;
  expect(types.PLAIN_CHOICE).toBe("plain");
});
