// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { afterEach, expect, test } from "vitest";
import { renderDocx } from "../../src/viewer/office/docxLibrary";

const fixture: string = fileURLToPath(
  import.meta.url.replace(
    /app\/ui\/tests\/office-viewer-library\/[^/]+$/,
    "fixtures/viewers/eta-altchunk.docx",
  ),
);

afterEach(() => {
  document.body.innerHTML = "";
});

test("alt_chunks_never_render", async () => {
  const file: Uint8Array = readFileSync(fixture);
  const bytes = file.buffer.slice(
    file.byteOffset,
    file.byteOffset + file.byteLength,
  ) as ArrayBuffer;
  const host = document.createElement("div");
  document.body.append(host);
  const root = host.attachShadow({ mode: "open" });
  const styles = document.createElement("div");
  const body = document.createElement("div");
  root.append(styles, body);

  await renderDocx(bytes, body, styles);

  expect(root.textContent).toContain("Before the embedded part.");
  expect(root.textContent).toContain("After it.");
  expect(root.textContent).not.toContain("Embedded HTML part");
  expect(document.querySelectorAll("iframe")).toHaveLength(0);
  expect(root.querySelectorAll("iframe")).toHaveLength(0);
});
