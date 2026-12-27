import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test, vi } from "vitest";
import {
  MAX_KEY_PATH_CHARS,
  MAX_TIER_KEYS,
  MAX_TIERS,
  PROVENANCE_TIMEOUT_MS,
  type Resolve,
  resolveConfig,
} from "../src/claude/config.js";

const DIR = fileURLToPath(new URL("../../fixtures/config/provenance/", import.meta.url));
const ERROR = "The agent's settings could not be read";
const CWD = "/tmp/alpha/beta-project";

type Raw = { sources: { source: string; settings: unknown; path?: string }[] };

const fixture = (name: string): Raw => JSON.parse(readFileSync(`${DIR}${name}`, "utf8"));

const answering = (answer: unknown) => vi.fn<Resolve>(async () => answer);

const sourcesOf = (...tiers: { source: string; settings: unknown; path?: string }[]) => ({
  effective: {},
  provenance: {},
  sources: tiers,
});

const EXPECTED: Record<string, { source: string; keys: string[] }[]> = {
  "levels.json": [
    { source: "user", keys: ["env.SAMPLE_VAR", "permissions.allow", "model", "hooks.Stop"] },
    {
      source: "project",
      keys: ["permissions.deny", "permissions.defaultMode", "model", "outputStyle"],
    },
    { source: "local", keys: ["env.SAMPLE_VAR", "env.ANTHROPIC_MODEL", "disableAllHooks"] },
  ],
  "managed.json": [
    { source: "user", keys: ["env.SAMPLE_VAR", "permissions.allow", "model"] },
    { source: "project", keys: ["permissions.deny", "model"] },
    { source: "local", keys: ["env.SAMPLE_VAR"] },
    { source: "managed", keys: ["permissions.deny", "model"] },
  ],
  "subfolder.json": [{ source: "user", keys: ["model"] }],
  "wrong-type-dropped.json": [{ source: "user", keys: ["model"] }],
};

// Paths whose values the answer may carry as effective values.
const ANSWERED = new Set([
  "model",
  "outputStyle",
  "permissions.defaultMode",
  "env.ANTHROPIC_MODEL",
]);

function leaves(value: unknown, path: string[], out: [string, string][]) {
  if (typeof value === "string") out.push([path.join("."), value]);
  else if (Array.isArray(value)) for (const v of value) leaves(v, path, out);
  else if (value && typeof value === "object") {
    for (const [k, v] of Object.entries(value)) leaves(v, [...path, k], out);
  }
  return out;
}

const strings = (value: unknown) => leaves(value, [], []).map(([, v]) => v);

const sorted = (keys: string[]) => [...keys].sort();

test("resolve_answers_key_paths_only", async () => {
  const names = readdirSync(DIR).filter((n) => n.endsWith(".json"));
  expect(names.length).toBeGreaterThan(0);
  for (const name of names) {
    const raw = fixture(name);
    const expected = EXPECTED[name];
    expect(expected, `no expectation for ${name}`).toBeDefined();
    const result = await resolveConfig(CWD, { resolve: answering(raw), platform: "darwin" });
    expect(result.error, name).toBeNull();
    expect(result.tiers.map((t) => t.source)).toEqual(expected?.map((t) => t.source));
    result.tiers.forEach((tier, i) => {
      expect(sorted(tier.keys), `${name} ${tier.source}`).toEqual(
        sorted(expected?.[i]?.keys ?? []),
      );
      const recorded = raw.sources[i];
      expect(tier.path, `${name} ${tier.source}`).toBe(recorded?.path ?? null);
    });

    const values = new Set(
      raw.sources.flatMap((s) =>
        leaves(s.settings, [], [])
          .filter(([path]) => !ANSWERED.has(path))
          .map(([, v]) => v),
      ),
    );
    for (const s of strings(result)) {
      expect(values.has(s), `${name} answered the value ${JSON.stringify(s)}`).toBe(false);
    }
    const text = JSON.stringify(result);
    for (const piece of ["echo sample", "Bash(", "secrets/**", 'SAMPLE_VAR":']) {
      expect(text.includes(piece), `${name} holds ${piece}`).toBe(false);
    }
  }
});

test("resolve_caps_hold", async () => {
  const tier = (i: number) => ({
    source: "user",
    settings: { model: `m-${i}` },
    path: `/home/someone/t-${i}.json`,
  });
  const run = async (answer: unknown) =>
    resolveConfig(CWD, { resolve: answering(answer), platform: "linux" });

  const atTiers = await run(sourcesOf(...Array.from({ length: MAX_TIERS }, (_, i) => tier(i))));
  expect(atTiers.tiers).toHaveLength(MAX_TIERS);
  const overTiers = await run(
    sourcesOf(...Array.from({ length: MAX_TIERS + 1 }, (_, i) => tier(i))),
  );
  expect(overTiers.error).toBeNull();
  expect(overTiers.tiers).toHaveLength(MAX_TIERS);

  const env = (n: number) =>
    Object.fromEntries(Array.from({ length: n }, (_, i) => [`FAKE_${i}`, "fake-value"]));
  const atKeys = await run(sourcesOf({ source: "user", settings: { env: env(MAX_TIER_KEYS) } }));
  expect(atKeys.tiers[0]?.keys).toHaveLength(MAX_TIER_KEYS);
  const overKeys = await run(
    sourcesOf({ source: "user", settings: { env: env(MAX_TIER_KEYS + 1) } }),
  );
  expect(overKeys.tiers[0]?.keys).toHaveLength(MAX_TIER_KEYS);

  const fits = "A".repeat(MAX_KEY_PATH_CHARS - "env.".length);
  const long = "B".repeat(MAX_KEY_PATH_CHARS + 1 - "env.".length);
  const paths = await run(
    sourcesOf({ source: "user", settings: { env: { [fits]: "x", [long]: "x", SHORT: "x" } } }),
  );
  const keys = paths.tiers[0]?.keys ?? [];
  expect(sorted(keys)).toEqual(sorted([`env.${fits}`, "env.SHORT"]));
  expect(keys.every((k) => k.length <= MAX_KEY_PATH_CHARS)).toBe(true);

  const named = await run(
    sourcesOf(
      { source: "user", settings: { model: "m" }, path: "relative/settings.json" },
      { source: "project", settings: { model: "m" }, path: `/${"p".repeat(4095)}` },
      { source: "local", settings: { model: "m" }, path: `/${"p".repeat(4096)}` },
      { source: "s".repeat(40), settings: { model: "m" } },
    ),
  );
  expect(named.tiers.map((t) => t.path)).toEqual([null, `/${"p".repeat(4095)}`, null, null]);
  expect(named.tiers[3]?.source).toBe("s".repeat(32));
});

test("resolve_times_out", async () => {
  expect(PROVENANCE_TIMEOUT_MS).toBe(10_000);
  const never = vi.fn<Resolve>(() => new Promise<unknown>(() => {}));
  const started = Date.now();
  let settled = false;
  const pending = resolveConfig(CWD, { resolve: never, platform: "darwin", timeoutMs: 50 }).then(
    (r) => {
      settled = true;
      return r;
    },
  );
  await new Promise((done) => setTimeout(done, 20));
  expect(settled).toBe(false);
  const result = await pending;
  expect(Date.now() - started).toBeGreaterThanOrEqual(45);
  expect(Date.now() - started).toBeLessThan(PROVENANCE_TIMEOUT_MS);
  expect(result.error).toBe(ERROR);
  expect(result.tiers).toEqual([]);
});

test("resolve_errors_are_reported", async () => {
  const rejecting = vi.fn<Resolve>(async () => {
    throw new Error("fake settings failure");
  });
  const throwing = vi.fn<Resolve>(() => {
    throw new Error("fake settings failure");
  });
  for (const failing of [rejecting, throwing]) {
    const result = await resolveConfig(CWD, { resolve: failing, platform: "darwin" });
    expect(result.error).toBe(ERROR);
    expect(result.tiers).toEqual([]);
    expect(JSON.stringify(result)).not.toContain("fake settings failure");
  }
});

test("registry_policy_is_read_on_windows", async () => {
  for (const platform of ["win32", "darwin", "linux"]) {
    const spy = answering(fixture("subfolder.json"));
    const result = await resolveConfig(CWD, { resolve: spy, platform });
    expect(result.error, platform).toBeNull();
    expect(spy).toHaveBeenCalledTimes(1);
    const opts = spy.mock.calls[0]?.[0];
    expect(opts?.cwd).toBe(CWD);
    expect(opts?.settingSources).toEqual(["user", "project", "local"]);
    expect(opts?.readRegistryPolicy, platform).toBeUndefined();
  }
});

test("env_model_is_answered", async () => {
  const raw = fixture("levels.json");
  const result = await resolveConfig(CWD, { resolve: answering(raw), platform: "darwin" });
  expect(result.effective.model).toBe("m-project");
  expect(result.effective.envModel).toBe("m-env-local");
  expect(result.effective.outputStyle).toBe("sample-style");
  expect(result.effective.disableAllHooks).toBe(false);
  expect(result.effective.managedHooksOnly).toBe(false);
  expect(result.effective.managedRulesOnly).toBe(false);
  const others = strings(JSON.parse(JSON.stringify(raw)).effective.env).filter(
    (v) => v !== "m-env-local",
  );
  expect(others.length).toBeGreaterThan(0);
  for (const v of others) expect(result.effective.envModel).not.toBe(v);
  expect(Object.values(result.effective)).not.toContain("l");

  const odd = await resolveConfig(CWD, {
    resolve: answering({
      effective: { model: 7, env: { ANTHROPIC_MODEL: 9 }, outputStyle: "bad\u0007style" },
      provenance: {},
      sources: [],
    }),
    platform: "darwin",
  });
  expect(odd.error).toBeNull();
  expect(odd.effective.model).toBeNull();
  expect(odd.effective.envModel).toBeNull();
  expect(odd.effective.outputStyle).toBeNull();
});
