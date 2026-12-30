import { expect, test } from "vitest";
import { read, sources, staticGraph } from "../interfaces-10/source";

const strip = (text: string) => text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/[^\n]*/g, "");

test("the_menu_is_lazy", () => {
  const bar = strip(read("app/ui/src/workspace/ActivityBar.tsx"));
  expect(bar).toMatch(
    /\blazy\s*\(\s*(?:async\s*)?\(\s*\)\s*=>\s*import\s*\(\s*["']\.\/activityMenu(?:\.tsx)?["']\s*\)/,
  );
  expect(bar, "no static import of the menu").not.toMatch(
    /(?:^|\n)\s*(?:import|export)\s+(?!type\b)[^;]*?from\s*["']\.\/activityMenu(?:\.tsx)?["']/,
  );
  expect(bar, "no side-effect import of the menu").not.toMatch(
    /(?:^|\n)\s*import\s*["']\.\/activityMenu(?:\.tsx)?["']/,
  );
  // The menu's one dynamic import is the lazy one.
  expect(bar.match(/import\s*\(\s*["']\.\/activityMenu/g) ?? []).toHaveLength(1);

  const initial = staticGraph("main.tsx");
  expect(initial.has("workspace/ActivityBar.tsx"), "the bar is in the first chunk").toBe(true);
  expect(initial.has("workspace/activityMenu.tsx"), "the menu is not").toBe(false);

  // Nothing else in the source reaches the menu statically either.
  for (const rel of sources()) {
    if (rel === "workspace/activityMenu.tsx") continue;
    const text = strip(read(`app/ui/src/${rel}`));
    expect(text, rel).not.toMatch(
      /(?:^|\n)\s*(?:import|export)\s+(?!type\b)[^;]*?from\s*["'][^"']*activityMenu(?:\.tsx)?["']/,
    );
  }
});
