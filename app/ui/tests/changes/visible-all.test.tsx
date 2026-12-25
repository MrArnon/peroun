import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { hiddenByRanges, hiddenCharacters, visibleText } from "../../src/changes/visible";

afterEach(cleanup);

const show = (text: string) => render(<div>{visibleText(text)}</div>).container;

// One of each kind the diff must not let through unseen.
const CASES: [number, string][] = [
  [0x7f, "DEL"],
  [0x85, "C1 control"],
  [0x9b, "C1 control"],
  [0xad, "soft hyphen"],
  [0x180e, "Mongolian vowel separator"],
  [0x2028, "line separator"],
  [0x2029, "paragraph separator"],
  [0x2061, "function application"],
  [0x2064, "invisible plus"],
  [0xfe0f, "variation selector"],
  [0xe0001, "language tag"],
  [0xe0041, "tag letter"],
  [0xe007f, "cancel tag"],
  [0xe0100, "variation selector supplement"],
];

const code = (c: number) => `U+${c.toString(16).toUpperCase().padStart(4, "0")}`;

test.each(CASES)("marks %s (%s)", (c) => {
  const ch = String.fromCodePoint(c);
  const root = show(`a${ch}b`);
  expect(root.textContent).toBe(`a<${code(c)}>b`);
  expect(hiddenCharacters(`a${ch}b`)).toEqual([code(c)]);
  expect(hiddenByRanges(c)).toBe(true);
});

test("a_tag_character_smuggled_line_is_marked_whole", () => {
  const smuggled = [..."hi"].map((ch) => String.fromCodePoint(0xe0000 + ch.charCodeAt(0))).join("");
  const root = show(`ok${smuggled}.`);
  expect(root.textContent).toBe("ok<U+E0068><U+E0069>.");
  expect(hiddenCharacters(`ok${smuggled}`)).toEqual(["U+E0068", "U+E0069"]);
});

test("ordinary_text_outside_the_bmp_stays", () => {
  for (const text of ["a\tb", "naïve", "\u{1F600} \u{20000}", "x = 1;"]) {
    expect(show(text).textContent).toBe(text);
    expect(hiddenCharacters(text)).toEqual([]);
    for (const ch of text)
      if (ch !== "\t") expect(hiddenByRanges(ch.codePointAt(0) ?? 0)).toBe(false);
  }
});
