import { expect, test } from "vitest";
import { read, readIfThere, SRC, sources, staticGraph } from "../interfaces-10/source";

// The new parts, each loaded through lazy() by its lane's files and never statically.
const NEW_LAZY = ["profiles/SignInGuide.tsx", "workspace/activityMenu.tsx"];

// The budget of every lazy chunk the release touches (spec, Budgets; Amendments from P11-S1, P14).
const BUDGETS: Record<string, number> = {
  SignInGuide: 3,
  activityMenu: 2,
  AccountSignIn: 4,
  ProfileForm: 4,
  ContextMenu: 2,
  otherFolders: 3,
  mcpRecheck: 2,
};

// Import lines in `text` that name `stem` and are not type-only.
const staticImportsOf = (text: string, stem: string): string[] => {
  const found: string[] = [];
  const clean = text.replace(/\/\*[\s\S]*?\*\//g, "");
  const re = /(?:^|\n)\s*(?:import|export)\s+(type\s+)?(?:[^;'"]*?\s+from\s+)?["']([^"']+)["']/g;
  for (const m of clean.matchAll(re)) {
    if (m[1]) continue;
    const spec = m[2] as string;
    if (
      spec
        .split("/")
        .pop()
        ?.replace(/\.tsx?$/, "") === stem
    )
      found.push(spec);
  }
  return found;
};

test("the_new_parts_are_lazy", async () => {
  const initial = staticGraph("main.tsx");
  expect(initial.has("App.tsx"), "the walk reaches the app").toBe(true);
  expect(initial.has("workspace/Workspace.tsx")).toBe(true);
  for (const rel of NEW_LAZY) {
    expect(readIfThere(`app/ui/src/${rel}`), `${rel} exists`).not.toBeNull();
    expect(initial.has(rel), `${rel} is not in the initial code`).toBe(false);
  }
  for (const rel of sources()) {
    const text = read(`app/ui/src/${rel}`);
    for (const target of NEW_LAZY) {
      const stem = (target.split("/").pop() as string).replace(/\.tsx$/, "");
      expect(staticImportsOf(text, stem), `${rel} imports ${stem} only through lazy()`).toEqual([]);
    }
  }
  for (const rel of NEW_LAZY) {
    const module = (await import(/* @vite-ignore */ `${SRC}${rel}`)) as Record<string, unknown>;
    expect(typeof module.default, `${rel} has a default export`).toBe("function");
  }
});

test("the_new_parts_are_lazy: their budgets", () => {
  for (const [name, kb] of Object.entries(BUDGETS)) {
    const text = read(`app/ui/lazy-chunks.d/${name}.json`);
    expect(JSON.parse(text), name).toEqual({ kb });
  }
});
