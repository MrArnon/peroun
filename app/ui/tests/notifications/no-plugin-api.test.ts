// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync, statSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const PLUGIN = "@tauri-apps/plugin-notification";
const srcDir: string = fileURLToPath(new URL("../../src/", import.meta.url));
const packagePath: string = fileURLToPath(new URL("../../package.json", import.meta.url));

function filesUnder(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir) as string[]) {
    const path = `${dir.replace(/\/$/, "")}/${name}`;
    if (statSync(path).isDirectory()) out.push(...filesUnder(path));
    else out.push(path);
  }
  return out;
}

test("no_plugin_api_in_the_ui", () => {
  const files = filesUnder(srcDir);
  expect(files.some((f) => f.endsWith("notify.ts"))).toBe(true);
  const offenders = files.filter((f) => (readFileSync(f, "utf8") as string).includes(PLUGIN));
  expect(offenders).toEqual([]);

  const pkg = JSON.parse(readFileSync(packagePath, "utf8") as string) as Record<
    string,
    Record<string, string> | undefined
  >;
  for (const field of [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
  ]) {
    expect(Object.keys(pkg[field] ?? {})).not.toContain(PLUGIN);
  }
});
