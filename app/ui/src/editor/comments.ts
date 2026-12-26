type Marks = { line?: string; block?: { open: string; close: string } };

const C: Marks = { line: "//", block: { open: "/*", close: "*/" } };
const HASH: Marks = { line: "#" };
const MARKUP: Marks = { block: { open: "<!--", close: "-->" } };

// One entry per grammar of the viewer's language table.
export const COMMENT_MARKS: Record<string, Marks> = {
  typescript: C,
  tsx: C,
  javascript: C,
  jsx: C,
  python: HASH,
  rust: C,
  csharp: C,
  java: C,
  go: C,
  c: C,
  cpp: C,
  sql: { line: "--", block: { open: "/*", close: "*/" } },
  bash: HASH,
  powershell: { line: "#", block: { open: "<#", close: "#>" } },
  json: {},
  yaml: HASH,
  toml: HASH,
  markdown: MARKUP,
  markup: MARKUP,
  css: { block: { open: "/*", close: "*/" } },
  scss: C,
  docker: HASH,
  ini: HASH,
  diff: {},
  kotlin: C,
  swift: C,
  ruby: HASH,
  php: C,
};
