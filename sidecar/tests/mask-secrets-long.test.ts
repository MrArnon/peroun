import { expect, test } from "vitest";
import { MAX_MASKED_CHARS, maskSecrets } from "../src/acp/limits.js";
import { MASK } from "../src/acp/types.js";

const N = 16 * 1024 * 1024;

test("masking_sixteen_mebibytes_does_not_throw", () => {
  const hostile = [
    "a".repeat(N),
    "a1".repeat(N / 2),
    "eyJ-".repeat(N / 4),
    `token=${"x".repeat(N)}`,
    `Bearer ${"x".repeat(N)}`,
    `https://u:${"x".repeat(N)}`,
    "ab ".repeat(N / 3),
  ];
  for (const text of hostile) {
    const out = maskSecrets(text, {});
    expect(out.endsWith(MASK), text.slice(0, 16)).toBe(true);
    expect(out.length, text.slice(0, 16)).toBeLessThanOrEqual(MAX_MASKED_CHARS + MASK.length);
  }
}, 60_000);

test("a_long_input_keeps_its_masked_head", () => {
  const head = "keep this prose token=fake-secret-value-1 and more ";
  const out = maskSecrets(head + "z ".repeat(N / 2), {});
  expect(out.startsWith("keep this prose token=… and more z z ")).toBe(true);
  expect(out).not.toContain("fake-secret-value-1");
});

test("a_secret_across_the_bound_never_shows", () => {
  const secret = "fake-env-secret-value-0123456789";
  const env = { FAKE_KEY: secret };
  for (const at of [MAX_MASKED_CHARS - 10, MAX_MASKED_CHARS - 5_000]) {
    const text = `${"w ".repeat(at / 2)}${secret}${" w".repeat(N / 2)}`;
    const out = maskSecrets(text, env);
    expect(out).not.toContain(secret.slice(0, 8));
  }
  const word = `${"w ".repeat((MAX_MASKED_CHARS - 20) / 2)}a1${"b2".repeat(40)} end`;
  expect(maskSecrets(word + " w".repeat(N / 2), {})).not.toContain("a1b2");
});

test("an_input_at_the_bound_is_masked_whole", () => {
  const text = `${"ab ".repeat((MAX_MASKED_CHARS - 30) / 3)}token=fake-secret-value-1`;
  expect(text.length).toBeLessThanOrEqual(MAX_MASKED_CHARS);
  const out = maskSecrets(text, {});
  expect(out.endsWith("token=…")).toBe(true);
  expect(out.length).toBe(text.length - "fake-secret-value-1".length + MASK.length);
});
