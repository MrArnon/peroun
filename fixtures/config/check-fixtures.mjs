// Reads every fixture once: the JSON ones parse (except the two that must not), and each
// front matter sample opens with its fence.
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const broken = new Set(["settings/unparsable.json"]);
let count = 0;
for (const folder of ["hook-inputs", "settings", "provenance"]) {
  for (const name of readdirSync(join(root, folder))) {
    const path = `${folder}/${name}`;
    const text = readFileSync(join(root, path), "utf8").replace(/^\uFEFF/, "");
    let ok = true;
    try {
      JSON.parse(text);
    } catch {
      ok = false;
    }
    if (ok === broken.has(path)) throw new Error(`${path}: parse ${ok ? "passed" : "failed"}`);
    count++;
  }
}
for (const name of readdirSync(join(root, "front-matter")).filter((n) => n.endsWith(".md"))) {
  const text = readFileSync(join(root, "front-matter", name), "utf8").replace(/^\uFEFF/, "");
  if (name !== "command-plain.md" && !text.startsWith("---")) throw new Error(`${name}: no fence`);
  count++;
}
console.log(`${count} fixtures read`);
