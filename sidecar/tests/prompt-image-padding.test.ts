import { expect, test } from "vitest";
import { MAX_PROMPT_IMAGES, parseImages } from "../src/claude/content.js";

const LIMIT = 11 * 1024 * 1024;

test("ten images that fill the core's 11 MiB pass despite each one's padding", () => {
  const sizes = Array.from({ length: MAX_PROMPT_IMAGES }, () => Math.floor(LIMIT / 10) - 1);
  sizes[sizes.length - 1] = LIMIT - sizes.slice(0, -1).reduce((a, b) => a + b, 0);
  expect(sizes.reduce((a, b) => a + b, 0)).toBe(LIMIT);
  expect(sizes.slice(0, -1).every((n) => n % 3 === 1)).toBe(true);
  const images = sizes.map((n) => ({
    mediaType: "image/png",
    data: Buffer.alloc(n, 1).toString("base64"),
  }));
  expect(parseImages(images)).toHaveLength(MAX_PROMPT_IMAGES);
});
