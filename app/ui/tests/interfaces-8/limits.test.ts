// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import * as limits from "../../src/config/limits";

const specUrl = new URL(
  "../../../../docs/specs/2026-12-30-agent-configuration.md",
  import.meta.url,
);
const spec: string = readFileSync(fileURLToPath(specUrl), "utf8");

type Row = { limit: string; constants: string[]; tagged: boolean };

const codeSpans = (s: string) => s.split("`").filter((_, i) => i % 2 === 1);
const plain = (s: string) =>
  s
    .split("`")
    .filter((_, i) => i % 2 === 0)
    .join(" ");
const numbers = (s: string) =>
  [...plain(s).matchAll(/\d+(?:,\d+)*/g)].map((m) => Number(m[0].replace(/,/g, "")));

const rows = (): Row[] => {
  const start = spec.indexOf("\n### Limits\n");
  const rest = spec.slice(start + 1);
  const section = rest.slice(0, rest.indexOf("\n## "));
  return section
    .split("\n")
    .filter((l) => l.startsWith("| ") && !l.startsWith("| What") && !l.startsWith("| ---"))
    .map((line) => {
      const cells = line
        .trim()
        .replace(/^\||\|$/g, "")
        .split("|")
        .map((c) => c.trim());
      const named = cells[2] ?? "";
      return {
        limit: cells[1] ?? "",
        constants: codeSpans(named),
        tagged: /\((host|sidecar)\)/.test(named),
      };
    });
};

const rowOf = (name: string): Row => {
  const found = rows().filter((r) => r.constants.includes(name));
  expect(found.length, `${name} is in the spec's Limits table`).toBeGreaterThan(0);
  return found[0] as Row;
};

// Each number the forms check, with its place in its row's Limit cell (code spans left out).
// A constant named by two rows has a place in each, in the table's order.
const PLACES: Record<string, number[]> = {
  MAX_RULES: [0],
  MAX_RULE_CHARS: [2],
  MAX_EXTRA_DIRS: [0],
  MAX_PATH_CHARS: [1],
  MAX_ENV_VARS: [0],
  MAX_ENV_VALUE_CHARS: [1],
  MAX_STYLE_NAME_CHARS: [1],
  MAX_COMMAND_CHARS: [1, 2],
  MAX_PADDING: [3],
  MAX_HOOK_GROUPS: [0],
  MAX_HOOKS_PER_GROUP: [1],
  MAX_MATCHER_CHARS: [0],
  MAX_HOOK_TIMEOUT_S: [4],
  MAX_SAMPLE_BYTES: [0],
};

const FORM_CHECKED = [
  "MAX_RULES",
  "MAX_RULE_CHARS",
  "MAX_EXTRA_DIRS",
  "MAX_PATH_CHARS",
  "MAX_ENV_VARS",
  "MAX_ENV_VALUE_CHARS",
  "MAX_STYLE_NAME_CHARS",
  "MAX_COMMAND_CHARS",
  "MAX_PADDING",
  "MAX_MATCHER_CHARS",
  "MAX_HOOK_TIMEOUT_S",
  "MAX_SAMPLE_BYTES",
];

const exported = limits as unknown as Record<string, unknown>;
const source = (v: unknown) => (v instanceof RegExp ? v.source : String(v));

// The task file names each fixed line once, as `NAME` "text", possibly across a line break.
const tasksUrl = new URL("../../../../docs/tasks/", import.meta.url);
const taskFile: string = (readdirSync(fileURLToPath(tasksUrl)) as string[])
  .filter((f) => f.startsWith("P8-T02-"))
  .map((f) => readFileSync(fileURLToPath(new URL(f, tasksUrl)), "utf8") as string)
  .join("\n");

const fixedLine = (name: string): string => {
  const at = taskFile.indexOf(`\`${name}\` "`);
  expect(at, `the task file names ${name}`).toBeGreaterThan(-1);
  const from = at + name.length + 4;
  return taskFile.slice(from, taskFile.indexOf('"', from)).replace(/\s*\n\s*/g, " ");
};

const specHookEvents = (): string[] => {
  const row = spec.split("\n").find((l) => l.startsWith("| Events |")) ?? "";
  const from = row.indexOf("E5):") + 4;
  return codeSpans(row.slice(from, row.indexOf(";", from)));
};

const eventNames = (v: unknown): string[] => {
  if (Array.isArray(v)) {
    return v.map((e) => {
      if (typeof e === "string") return e;
      const o = e as { event?: string; name?: string };
      return o.event ?? o.name ?? "";
    });
  }
  return Object.keys(v as object);
};

test("ui_limits_match_the_core", () => {
  for (const name of FORM_CHECKED) {
    expect(typeof exported[name], `config/limits.ts exports ${name}`).toBe("number");
  }
  const table = rows().filter((r) => !r.tagged);
  let compared = 0;
  for (const [name, value] of Object.entries(exported)) {
    if (typeof value !== "number") continue;
    const named = table.filter((r) => r.constants.includes(name));
    if (named.length === 0) continue;
    for (const [i, row] of named.entries()) {
      const nums = numbers(row.limit);
      const place = PLACES[name]?.[i];
      const want = place === undefined ? nums : [nums[place]];
      expect(want, `${name} against ${row.limit}`).toContain(value);
    }
    compared++;
  }
  expect(compared).toBeGreaterThanOrEqual(FORM_CHECKED.length);

  for (const name of ["NAME_PATTERN", "ENV_NAME_PATTERN"]) {
    if (!(name in exported)) continue;
    expect(source(exported[name]), name).toBe(codeSpans(rowOf(name).limit)[0]);
  }
  expect("ENV_NAME_PATTERN" in exported, "the environment form checks names").toBe(true);

  expect(limits.STAMP_POLL_MS).toBe(5_000);
  expect(limits.MASK).toBe("\u2022\u2022\u2022");
  expect(limits.NO_BYPASS_LINE).toBe(fixedLine("TEXT_NO_BYPASS"));
  expect(limits.NOT_SANDBOX_LINE).toBe(fixedLine("TEXT_NOT_SANDBOX"));
  expect(limits.NO_BYPASS_LINE).toBe(
    "Peroun does not set the mode that skips every permission prompt; change it outside Peroun if you mean to",
  );
  expect(limits.NOT_SANDBOX_LINE).toBe(
    "This is not a sandbox: the command can read and change your files",
  );
  expect([...limits.BUILT_IN_STYLES]).toEqual(["default", "Explanatory", "Learning", "Proactive"]);
  const events = specHookEvents();
  expect(events).toHaveLength(35);
  expect(eventNames(limits.HOOK_EVENTS)).toEqual(events);
});
