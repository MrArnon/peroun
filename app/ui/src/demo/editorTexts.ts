// Synthetic data the editor scenes' mocked core answers with.

import type {
  CompletionItem,
  Diagnostic,
  LanguageInfo,
  SearchFile,
  SearchResults,
  StatusEntry,
  StatusList,
} from "../api";
import { dir } from "./parts";
import { BETA } from "./viewerTexts";

export const ROOT = dir("beta");
export const OTHER = dir("gamma");
export const OUTSIDE = "/work/elsewhere/notes.ts";

export const GAMMA = `import { withRetry } from "./beta";

export async function fetchPage(url: string): Promise<string> {
  return withRetry(async () => {
    const answer = await fetch(url);
    if (!answer.ok) throw new Error(\`status \${answer.status}\`);
    return answer.text();
  });
}
`;

export const NOTES = `// Scratch notes kept beside the project.
export const TODO = ["split the cache", "retry the upload"];
`;

/** The project's folders and files, as paths from the root; folders end with "/". */
export const TREE = [
  "data/",
  "data/legacy.txt",
  "data/retries.log",
  "dist/",
  "dist/index.js",
  "docs/",
  "docs/beta-guide.md",
  "docs/guide.md",
  "node_modules/",
  "node_modules/left-pad/",
  "src/",
  "src/alphabet.ts",
  "src/beta.test.ts",
  "src/beta.ts",
  "src/gamma.ts",
  "src/index.ts",
  "tests/",
  "tests/beta/",
  "tests/beta/setup.ts",
  "README.md",
  "package.json",
  "tsconfig.json",
];

const entry = (path: string, over: Partial<StatusEntry>): StatusEntry => ({
  path,
  oldPath: null,
  staged: null,
  unstaged: null,
  untracked: false,
  ignored: false,
  conflicted: false,
  ...over,
});

export const STATUS: StatusList = {
  repo: true,
  branch: "demo/retry",
  truncated: false,
  entries: [
    entry("README.md", { unstaged: "modified" }),
    entry("docs/beta-guide.md", { staged: "added" }),
    entry("package.json", { staged: "modified", unstaged: "modified" }),
    entry("src/alphabet.ts", { untracked: true }),
    entry("src/beta.ts", { unstaged: "modified" }),
    entry("src/gamma.ts", { staged: "modified" }),
    entry("dist/", { ignored: true }),
    entry("node_modules/", { ignored: true }),
  ],
};

const GUIDE_STAGED = `# Retry guide

Calls to the network go through \`withRetry\`. It waits 200 ms after the first failure and twice as
long after each one after that, up to five tries.

Set \`factor: 1\` for a fixed wait.
`;

const PACKAGE_HEAD = `{
  "name": "demo-beta",
  "version": "1.3.0",
  "type": "module",
  "scripts": { "test": "node --test" }
}
`;

const PACKAGE_STAGED = `{
  "name": "demo-beta",
  "version": "1.4.0",
  "type": "module",
  "scripts": { "test": "node --test", "check": "node --check src/index.js" }
}
`;

const GAMMA_HEAD = GAMMA.replace("withRetry(async () => {", "withRetry(async function () {");

/** What each staged file was at the last commit and is in the index. */
export const STAGED: Record<string, [head: string, staged: string]> = {
  "docs/beta-guide.md": ["", GUIDE_STAGED],
  "package.json": [PACKAGE_HEAD, PACKAGE_STAGED],
  "src/gamma.ts": [GAMMA_HEAD, GAMMA],
};

const hit = (line: number, text: string) => {
  const column = text.toLowerCase().indexOf("retry");
  return { line, column, length: 5, text, cut: 0 };
};

const hitsIn = (text: string) =>
  text.split("\n").flatMap((line, i) => (/retry/i.test(line) ? [hit(i + 1, line)] : []));

const two = (n: number) => String(n).padStart(2, "0");
const logLine = (i: number) =>
  `09:${two(Math.floor(i / 60) % 60)}:${two(i % 60)} retry ${(i % 5) + 1} of 5 after ${200 * 2 ** (i % 5)} ms`;

const CODE: SearchFile = { path: "src/beta.ts", hits: hitsIn(BETA.now) };
const LOG: SearchFile = {
  path: "data/retries.log",
  // The core stops at 2,000; the demo draws fewer rows so its scene stays quick to render.
  hits: Array.from({ length: 60 }, (_, i) => hit(i + 1, logLine(i))),
};

/** A search for "retry" that stopped at the cap. */
export const SEARCH: SearchResults = {
  files: [CODE, LOG],
  matches: 2000,
  capped: true,
  timedOut: false,
  error: null,
};

export const TS_SERVER = "/usr/local/bin/demo-ts-server";
export const PY_SERVER = "demo-py-server";

export const LANGUAGES: LanguageInfo[] = [
  {
    group: "typescript",
    name: "TypeScript",
    programs: ["demo-ts-server"],
    found: TS_SERVER,
    chosen: null,
    hint: "npm install -g demo-ts-server",
  },
  {
    group: "python",
    name: "Python",
    programs: [PY_SERVER],
    found: null,
    chosen: null,
    hint: `pipx install ${PY_SERVER}`,
  },
];

const at = (line: number, from: number, to: number) => ({
  start: { line, character: from },
  end: { line, character: to },
});

// Zero-based lines of the beta text.
export const DIAGNOSTICS: Diagnostic[] = [
  {
    range: at(15, 18, 23),
    severity: "error",
    message:
      "Argument of type 'number | undefined' is not assignable to parameter of type 'number'.",
    source: "demo-ts",
    code: "2345",
  },
  {
    range: at(29, 8, 15),
    severity: "warning",
    message: "'entries' is never reassigned. Use 'const' instead.",
    source: "demo-ts",
    code: null,
  },
];

export const HOVER = [
  "```ts",
  "(property) delayMs: number",
  "```",
  "The wait before the second try, in **milliseconds**.",
  "",
  "- each later wait is `factor` times longer",
].join("\n");

const option = (index: number, label: string, detail: string): CompletionItem => ({
  label,
  kind: "property",
  detail,
  documentation: null,
  insert: label,
  snippet: false,
  range: null,
  sortText: null,
  filterText: null,
  index,
});

export const COMPLETIONS: CompletionItem[] = [
  option(0, "attempts", "number"),
  option(1, "delayMs", "number"),
  option(2, "factor", "number"),
];
