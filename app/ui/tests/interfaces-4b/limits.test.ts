// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import * as htmlLimits from "../../src/viewer/html/limits";
import * as pdfLimits from "../../src/viewer/pdf/limits";
import * as reviewLimits from "../../src/viewer/review/limits";
import * as slidesLimits from "../../src/viewer/slides/limits";
import * as tableLimits from "../../src/viewer/table/limits";
import * as dropLimits from "../../src/workspace/drop/limits";

const MODULES: Record<string, Record<string, unknown>> = {
  "app/ui/src/viewer/review/limits.ts": reviewLimits as unknown as Record<string, unknown>,
  "app/ui/src/viewer/table/limits.ts": tableLimits as unknown as Record<string, unknown>,
  "app/ui/src/viewer/html/limits.ts": htmlLimits as unknown as Record<string, unknown>,
  "app/ui/src/viewer/slides/limits.ts": slidesLimits as unknown as Record<string, unknown>,
  "app/ui/src/viewer/pdf/limits.ts": pdfLimits as unknown as Record<string, unknown>,
  "app/ui/src/workspace/drop/limits.ts": dropLimits as unknown as Record<string, unknown>,
};

const specUrl = new URL("../../../../docs/specs/2026-12-31-viewers-follow-up.md", import.meta.url);
const spec: string = readFileSync(fileURLToPath(specUrl), "utf8");

const UNITS: Record<string, number> = { KiB: 1024, MiB: 1024 ** 2, GiB: 1024 ** 3 };

// The first number of a value cell's part with its unit: "16 MiB", "300 ms", "2^20", "1.5 GiB".
const amountOf = (part: string): number => {
  const m = /(\d+(?:,\d{3})*(?:\.\d+)?)(?:\^(\d+))?\s*([A-Za-z]*)/.exec(part);
  if (!m) throw new Error(`no number in ${part}`);
  let value = Number(m[1].replace(/,/g, ""));
  if (m[2]) value **= Number(m[2]);
  return value * (UNITS[m[3]] ?? 1);
};

type Row = { names: string[]; values: number[]; file: string; line: string };

const rows = (): Row[] => {
  const start = spec.indexOf("\n### Limits\n");
  expect(start).toBeGreaterThan(-1);
  const rest = spec.slice(start + 1);
  const section = rest.slice(0, rest.indexOf("\n## "));
  return section
    .split("\n")
    .filter((l) => l.startsWith("| ") && !l.startsWith("| Limit") && !l.startsWith("| ---"))
    .map((line) => {
      const cells = line
        .trim()
        .replace(/^\||\|$/g, "")
        .split("|")
        .map((c) => c.trim());
      const pieces = (cells[2] ?? "").split("`");
      const names = pieces.filter(
        (_, i) => i % 2 === 1 && !(pieces[i - 1] ?? "").trimEnd().endsWith("="),
      );
      const values = (cells[1] ?? "").split(", ").map(amountOf);
      return { names, values, file: (cells[3] ?? "").replace(/`/g, ""), line };
    });
};

test("ui_follow_up_limits_match_the_spec", () => {
  const all = rows();
  expect(all.length).toBeGreaterThan(40);
  const ui = all.filter((r) => r.file.endsWith(".ts"));
  const checked = new Set<string>();
  for (const row of ui) {
    expect(row.names.length, row.line).toBe(row.values.length);
    const mod = MODULES[row.file];
    expect(mod, `${row.file} is imported here`).toBeDefined();
    row.names.forEach((name, i) => {
      expect(mod[name], `${name} in ${row.file}`).toBe(row.values[i]);
      checked.add(name);
    });
  }
  expect([...checked].sort()).toEqual(
    [
      "COMMENTS_MAX",
      "COMMENT_MAX_CHARS",
      "QUOTED_LINES_MAX",
      "QUOTED_LINE_MAX",
      "REVIEW_TEXT_MAX",
      "FILTER_DEBOUNCE_MS",
      "HTML_FILES_MAX",
      "HTML_FILE_MAX",
      "HTML_FILES_TOTAL",
      "HTML_CSS_MAX",
      "HTML_READS_AT_ONCE",
      "HTML_IMPORT_DEPTH",
      "HTML_SRCDOC_MAX",
      "MEDIA_AT_ONCE",
      "MEDIA_MAX",
      "OUTLINE_MAX_ITEMS",
      "OUTLINE_MAX_DEPTH",
      "OUTLINE_TITLE_MAX",
      "DROP_OPEN_MAX",
    ].sort(),
  );
  expect(Object.keys(MODULES).sort()).toEqual([...new Set(ui.map((r) => r.file))].sort());
});
