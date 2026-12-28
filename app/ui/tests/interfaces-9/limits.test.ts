// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import * as limits from "../../src/releaseLimits";

const UI_LIMITS: Record<string, number> = {
  AGENT_START_NOTE_MS: 1_000,
  MODEL_CACHE_KEYS_MAX: 16,
  MODEL_CACHE_ROWS_MAX: 64,
  MODEL_CACHE_BYTES_MAX: 32_768,
  SLASH_ROWS_MAX: 50,
  COMPOSER_NARROW_PX: 420,
  NESTED_REPOS_MAX: 16,
  PANE_MIN_PX: 280,
  PANE_KEY_STEP_PCT: 2,
  PANE_KEY_BIG_STEP_PCT: 10,
  TREE_DRAG_START_PX: 6,
  TASK_CHIPS_MAX: 3,
  NOTICE_MS: 8_000,
  NOTICES_MAX: 3,
  TEST_NOTIFY_DELAY_S: 5,
};

const spec: string = readFileSync(
  fileURLToPath(new URL("../../../../docs/specs/2027-01-04-release-1-0.md", import.meta.url)),
  "utf8",
);

// The constants of the Limits table's rows marked "(UI)".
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

test("release_limits_match_the_spec", () => {
  expect(new Set(uiNamesInSpec())).toEqual(new Set(Object.keys(UI_LIMITS)));
  const actual = limits as unknown as Record<string, unknown>;
  for (const [name, value] of Object.entries(UI_LIMITS)) {
    expect(actual[name], `releaseLimits.ts exports ${name}`).toBe(value);
  }
});
