// @vitest-environment node
import { expect, test } from "vitest";
import { compact, declared, diffCss, rules } from "./rules";

test("the_diff_column_spans_the_longest_line", () => {
  const css = diffCss();
  const diffRules = rules(css).filter((r) => r.selectors.includes(".diff"));
  expect(diffRules.length, "a .diff rule in ui/diff.css").toBeGreaterThan(0);
  const columns = diffRules.flatMap((r) => declared(r.body, "grid-template-columns"));
  expect(columns.length, ".diff declares grid-template-columns").toBeGreaterThan(0);
  for (const value of columns) expect(compact(value)).toBe("minmax(max-content,1fr)");
  expect(compact(css)).not.toContain("minmax(100%,max-content)");
});
