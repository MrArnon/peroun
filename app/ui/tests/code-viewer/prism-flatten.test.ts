// @vitest-environment node
import { beforeAll, expect, test } from "vitest";
import { flatten, type PrismToken, SYNTAX_CLASSES } from "../../src/viewer/tokens/flatten";

type PrismLike = {
  tokenize: (text: string, grammar: unknown) => PrismToken[];
  languages: Record<string, unknown>;
};

let Prism: PrismLike;

beforeAll(async () => {
  await import("../../src/viewer/tokens/prismSetup");
  const library = "prismjs";
  const loaded = await import(/* @vite-ignore */ library);
  await import(/* @vite-ignore */ `${library}/components/prism-typescript.js`);
  Prism = (loaded.default ?? loaded) as PrismLike;
});

test("prism_tokens_flatten", () => {
  expect([...SYNTAX_CLASSES].sort()).toEqual(
    [
      "keyword",
      "string",
      "comment",
      "number",
      "function",
      "type",
      "constant",
      "tag",
      "punctuation",
    ].sort(),
  );

  const grammar = Prism.languages.typescript;
  expect(flatten(Prism.tokenize('const a = "b"; // c', grammar))).toEqual([
    [
      { text: "const", type: "keyword" },
      { text: " a ", type: null },
      { text: "=", type: "punctuation" },
      { text: " ", type: null },
      { text: '"b"', type: "string" },
      { text: ";", type: "punctuation" },
      { text: " ", type: null },
      { text: "// c", type: "comment" },
    ],
  ]);

  expect(flatten(Prism.tokenize("`a\nb`", grammar))).toEqual([
    [{ text: "`a", type: "string" }],
    [{ text: "b`", type: "string" }],
  ]);
});
