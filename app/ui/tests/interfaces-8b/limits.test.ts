// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import * as limits from "../../src/config/limits";

const specUrl = new URL(
  "../../../../docs/specs/2027-01-03-agent-configuration-follow-up.md",
  import.meta.url,
);
const spec: string = readFileSync(fileURLToPath(specUrl), "utf8");

type Row = { limit: string; constants: string[]; mirrored: boolean };

const codeSpans = (s: string) => s.split("`").filter((_, i) => i % 2 === 1);
const plain = (s: string) =>
  s
    .split("`")
    .filter((_, i) => i % 2 === 0)
    .join(" ");
// Digits glued to a letter ("P8-S2", "E4") are names, not numbers.
const numbers = (s: string) =>
  [...plain(s).matchAll(/(?<![A-Za-z0-9])\d+(?:,\d+)*/g)].map((m) =>
    Number(m[0].replace(/,/g, "")),
  );

const rows = (): Row[] => {
  const start = spec.indexOf("\n### Limits\n");
  expect(start, "the spec has a Limits section").toBeGreaterThan(-1);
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
        mirrored: /\(UI\)|the UI mirrors it/.test(named),
      };
    });
};

// The UI's rows of the follow-up's table, with the place of each number in its Limit cell.
const UI_ROWS: Record<string, number> = {
  MAX_PROFILE_NAME_CHARS: 1,
};

const exported = limits as unknown as Record<string, unknown>;

test("ui_limits_match_the_core", () => {
  const table = rows();
  expect(table.length).toBeGreaterThan(15);
  const mirrored = table.filter((r) => r.mirrored).flatMap((r) => r.constants);
  expect(mirrored.sort(), "the UI rows of the table").toEqual(Object.keys(UI_ROWS).sort());

  for (const [name, place] of Object.entries(UI_ROWS)) {
    expect(typeof exported[name], `config/limits.ts exports ${name}`).toBe("number");
    const row = table.find((r) => r.constants.includes(name));
    expect(row, `${name} is in the table`).toBeDefined();
    expect(exported[name], `${name} against ${row?.limit}`).toBe(numbers(row?.limit ?? "")[place]);
  }
  expect(exported.MAX_PROFILE_NAME_CHARS).toBe(64);

  // Any other number the UI exports under a name of the follow-up's table matches its row.
  for (const [name, value] of Object.entries(exported)) {
    if (typeof value !== "number" || name in UI_ROWS) continue;
    const named = table.filter((r) => r.constants.includes(name));
    for (const row of named) {
      expect(numbers(row.limit), `${name} against ${row.limit}`).toContain(value);
    }
  }
});
