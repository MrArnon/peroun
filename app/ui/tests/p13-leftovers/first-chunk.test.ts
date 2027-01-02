import { expect, test, vi } from "vitest";
import { read, staticGraph } from "../interfaces-10/source";

vi.mock("../../src/api");

const NAME = "ACCOUNT_TAB_KEEP_MS";
const code = (rel: string): string => read(`app/ui/src/${rel}`).replace(/\/\*[\s\S]*?\*\//g, "");

test("the_first_chunk_has_no_tab_keep_constant", async () => {
  const limits = (await import("../../src/releaseLimits")) as unknown as Record<string, unknown>;
  expect(Object.keys(limits)).not.toContain(NAME);

  const first = [...staticGraph()];
  expect(first).not.toContain("profiles/SignInGuide.tsx");
  for (const rel of first) {
    expect(code(rel), `${rel} names ${NAME}`).not.toMatch(new RegExp(`\\b${NAME}\\b`));
  }

  const guide = code("profiles/SignInGuide.tsx");
  expect(guide).toMatch(new RegExp(`\\b(?:const|let)\\s+${NAME}\\b[^=]*=\\s*60_?000\\b`));
  expect(guide).not.toMatch(new RegExp(`import\\s[^;]*\\b${NAME}\\b`));
});
