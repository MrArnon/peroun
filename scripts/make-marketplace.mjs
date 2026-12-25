#!/usr/bin/env node
// Writes a synthetic local plugin marketplace for manual checks:
//   node scripts/make-marketplace.mjs <folder> [count]
// The folder must not exist yet. Every plugin holds one harmless command and nothing that runs.
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const [folder, countArg = "30"] = process.argv.slice(2);
const count = Number(countArg);
if (!folder || !Number.isInteger(count) || count < 1 || count > 500) {
  console.error("usage: node scripts/make-marketplace.mjs <folder> [count, 1 to 500]");
  process.exit(2);
}
const root = path.resolve(folder);
if (fs.existsSync(root)) {
  console.error(`${root} already exists; give a new folder`);
  process.exit(2);
}

const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
};

const plugins = [];
for (let n = 1; n <= count; n += 1) {
  const name = `check-plugin-${String(n).padStart(3, "0")}`;
  const description = `Synthetic plugin ${n} of ${count} for manual checks`;
  const dir = path.join(root, "plugins", name);
  write(
    path.join(dir, ".claude-plugin", "plugin.json"),
    `${JSON.stringify({ name, version: "0.1.0", description }, null, 2)}\n`,
  );
  write(
    path.join(dir, "commands", "hello.md"),
    `---\ndescription: Print a greeting.\n---\n\n# Hello\n\nSay hello from ${name}.\n`,
  );
  plugins.push({ name, source: `./plugins/${name}`, description, version: "0.1.0" });
}

const market = {
  name: "check-market",
  owner: { name: "Check Owner" },
  metadata: { description: "Synthetic marketplace for manual checks", version: "1.0.0" },
  plugins,
};
write(
  path.join(root, ".claude-plugin", "marketplace.json"),
  `${JSON.stringify(market, null, 2)}\n`,
);
console.log(`${count} plugins in ${root}`);
