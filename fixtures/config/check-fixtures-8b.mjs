// Reads every Plan 8b fixture once: each diff pair has git's output with at least one hunk header,
// the JSON files parse (the gemini project file and the opencode JSONC ones after their comments
// and trailing commas go), each history case pairs entries with inputs, and the trees exist.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const files = (dir) =>
  readdirSync(dir)
    .filter((n) => n !== ".markdownlint.jsonc")
    .flatMap((n) => {
      const p = join(dir, n);
      return statSync(p).isDirectory() ? files(p) : [p];
    });
let count = 0;
for (const name of readdirSync(join(root, "diff")).filter((n) => n.endsWith(".git"))) {
  const base = name.slice(0, -4);
  for (const ext of ["old", "new"]) {
    if (!existsSync(join(root, "diff", `${base}.${ext}`)))
      throw new Error(`${base}.${ext} missing`);
  }
  const git = readFileSync(join(root, "diff", name), "utf8");
  if (!/^@@ -\d+(,\d+)? \+\d+(,\d+)? @@/m.test(git)) throw new Error(`${name}: no hunk header`);
  count += 3;
}
const jsonc = (t) => t.replace(/^\s*\/\/.*$/gm, "").replace(/,(\s*[}\]])/g, "$1");
for (const folder of ["plugins", "imports", "history", "others"]) {
  for (const p of files(join(root, folder))) {
    const rel = relative(root, p);
    if (p.endsWith(".json") || p.endsWith(".jsonc")) {
      const text = readFileSync(p, "utf8");
      JSON.parse(/opencode|\.gemini\/settings\.json$|\.opencode\//.test(rel) ? jsonc(text) : text);
    }
    count++;
  }
}
for (const name of readdirSync(join(root, "history"))) {
  const { history, inputs } = JSON.parse(readFileSync(join(root, "history", name), "utf8"));
  if (!history.length || !inputs.length || history[0].event.kind !== "userPrompt") {
    throw new Error(`history/${name}: no entries or inputs`);
  }
}
console.log(`${count} fixtures read`);
