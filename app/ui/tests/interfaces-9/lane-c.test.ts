// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));
const read = (rel: string): string => readFileSync(`${src}${rel}`, "utf8");

test("controls_stylesheet_is_empty_and_loaded", () => {
  expect(read("ui/controls.css").trim(), "ui/controls.css is empty until its lane").toBe("");
  expect(read("main.tsx")).toMatch(/import\s+["']\.\/ui\/controls\.css["']/);
});
