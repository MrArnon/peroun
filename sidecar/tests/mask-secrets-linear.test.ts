import { expect, test } from "vitest";
import { maskSecrets } from "../src/acp/limits.js";
import { MASK, STDERR_RING_BYTES } from "../src/acp/types.js";

// The spec's literal shapes: the reference the linear forms must agree with.
const SPEC_SHAPES = [
  /\b(?:bearer|basic)\s+[A-Za-z0-9._~+/=-]{8,}/gi,
  /\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}/g,
  /(?<=:\/\/[^\s:@/]{1,256}:)[^\s@/]{1,256}(?=@)/g,
  /(?<=(?:token|secret|password|passwd|api_?key|auth_?key|credential)[A-Za-z0-9_]*["']?\s{0,4}[:=]\s{0,4}["']?)[^\s"',;]{8,}/gi,
  /(?=[A-Za-z0-9_-]*\d)(?=[A-Za-z0-9_-]*[A-Za-z])\b[A-Za-z0-9_-]{32,}/g,
];

const reference = (text: string) => SPEC_SHAPES.reduce((out, r) => out.replace(r, MASK), text);

function seeded(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s * 1_664_525 + 1_013_904_223) >>> 0;
    return s / 2 ** 32;
  };
}

const PIECES = [
  "eyJ",
  "abcdefgh",
  "abc",
  "12345678",
  ".",
  "-",
  "_",
  " ",
  "1",
  "x",
  "=",
  ":",
  "token=",
  "Bearer ",
  "://u:",
  "@",
  "/",
  '"',
  "a".repeat(32),
  "9".repeat(30),
  "eyJ-",
];

const TOKEN_PIECES = ["eyJ", "abcdefgh", "eyJabcdefgh.", "abcdefgh.", "abcdefg", ".", "-", "x1"];

test("masking_agrees_with_the_spec_shapes", () => {
  const rand = seeded(6);
  for (const pieces of [PIECES, TOKEN_PIECES]) {
    for (let n = 0; n < 5_000; n++) {
      let text = "";
      const parts = 1 + Math.floor(rand() * 24);
      for (let k = 0; k < parts; k++) text += pieces[Math.floor(rand() * pieces.length)];
      expect(maskSecrets(text, {}), text).toBe(reference(text));
    }
  }
});

test("masking_a_long_run_takes_linear_time", () => {
  const n = STDERR_RING_BYTES;
  const hostile = [
    "a".repeat(n),
    "a1".repeat(n / 2),
    "eyJ-".repeat(n / 4),
    "eyJabcdefgh.".repeat(Math.floor(n / 12)),
    "eyJ".repeat(Math.floor(n / 3)),
    `token=${"x".repeat(n)}`,
  ];
  for (const text of hostile) {
    const start = performance.now();
    maskSecrets(text, {});
    expect(performance.now() - start, text.slice(0, 16)).toBeLessThan(500);
  }
});
