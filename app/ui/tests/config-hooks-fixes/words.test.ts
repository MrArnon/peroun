// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import * as words from "../../src/config/hooks/words";

const host: string = readFileSync(
  fileURLToPath(new URL("../../../src-tauri/src/config/types.rs", import.meta.url)),
  "utf8",
);

test("hook_words_match_the_core", () => {
  for (const [name, text] of Object.entries(words)) {
    const found = host.match(new RegExp(`pub const ${name}: &str = "([^"]*)";`));
    expect(found?.[1], name).toBe(text);
  }
});
