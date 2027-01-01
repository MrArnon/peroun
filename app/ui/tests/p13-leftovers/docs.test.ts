import { expect, test } from "vitest";
import { read } from "../interfaces-10/source";

const SPEC_120 = "docs/specs/2026-12-31-release-1-2-0.md";
const P12_T02 = "docs/tasks/P12-T02-the-sign-in-in-the-core.md";
const P12_T03 = "docs/tasks/P12-T03-the-sign-in-page.md";
const SPEC_111 = "docs/specs/2027-01-12-release-1-1-1.md";
const P2_T16 = "docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md";

// Line breaks and typographic apostrophes never decide a match.
const flat = (rel: string): string =>
  read(rel)
    .replace(/\r/g, "")
    .replace(/[\u2018\u2019]/g, "'")
    .replace(/\s+/g, " ");

const NEW_FIRST = /at \+5,000 ms or once the guide's last call has answered, whichever is later/;
const OLD_FIRST = /the first at \+5,000 ms(?! or once)/;

// The words around the first match, or null, so a failure does not print the whole file.
const hit = (text: string, re: RegExp): string | null => {
  const m = re.exec(text);
  return m ? text.slice(Math.max(0, m.index - 60), m.index + m[0].length + 60) : null;
};

// The text from `start` up to the first `end` after it.
const between = (text: string, start: string, end: RegExp): string => {
  const from = text.indexOf(start);
  expect(from, `${start} is there`).toBeGreaterThan(-1);
  const rest = text.slice(from + start.length);
  const stop = rest.search(end);
  return stop < 0 ? rest : rest.slice(0, stop);
};

test("spec_1_2_0_b4_and_d4_say_whichever_is_later", () => {
  const text = flat(SPEC_120);
  expect(hit(text, OLD_FIRST), "the old wording").toBeNull();
  expect(between(text, "**B4.", / \*\*B5\.| ### /)).toMatch(NEW_FIRST);
  expect(between(text, "**D4 (I4).**", / - \*\*D5/)).toMatch(NEW_FIRST);
});

test("p12_t03_says_whichever_is_later", () => {
  const text = flat(P12_T03);
  expect(hit(text, OLD_FIRST), "the old wording").toBeNull();
  expect(hit(text, NEW_FIRST), "the new wording").not.toBeNull();
});

test("p12_t02_a4_follows_f1_and_names_the_guard_tests", () => {
  const text = flat(P12_T02);
  const a4 = between(text, "- A4:", / - A5:/);
  expect(a4).toMatch(/only when it reads signed in/);
  expect(a4).not.toMatch(/uses its answer(?! only when)/);

  const tests = between(text, "## Tests", / ## /);
  const native = read("app/src-tauri/tests/account_native.rs");
  for (const name of [
    "a_signed_out_answer_read_before_the_login_wrote_asks_once_more",
    "the_first_poll_comes_after_the_pre_run_answer",
  ]) {
    expect(native, `account_native.rs has ${name}`).toContain(`fn ${name}()`);
    expect(tests, `the test list names ${name}`).toContain(`\`${name}\``);
  }
});

test("spec_1_1_1_intent_names_1_3_0", () => {
  const intent = between(flat(SPEC_111), "## Intent", / ## /);
  expect(intent).toMatch(/1\.3\.0/);
  expect(intent).not.toMatch(/later release \(1\.2\.0\)/);
});

test("p2_t16_has_the_tool_rows_row", () => {
  const text = flat(P2_T16);
  const row =
    "Tool rows in a narrow chat view (about 120 px): each name shows at least its first letters, the counts' tooltip holds them";
  const at = text.indexOf(row);
  expect(at, "the row is there").toBeGreaterThan(-1);
  expect(text.slice(at - 6, at)).toBe("- [ ] ");
  expect(at).toBeGreaterThan(text.lastIndexOf("About Peroun shows 1.2.0"));
  expect(text.slice(0, at).lastIndexOf("1.3.0")).toBeGreaterThan(
    text.lastIndexOf("About Peroun shows 1.2.0"),
  );
});
