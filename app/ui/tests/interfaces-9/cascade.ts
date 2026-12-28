// @ts-expect-error the UI's types leave out Node.js
import { execFileSync } from "node:child_process";
// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";

type Bytes = { length: number; indexOf(b: number, from: number): number } & {
  subarray(a: number, b?: number): { toString(enc: string): string };
};

export const ROOT: string = fileURLToPath(new URL("../../../../", import.meta.url));
const SRC = "app/ui/src/";
const SOURCE = /\.(ts|tsx|css)$/;

// The UI's sources, keyed by their path under app/ui/src.
export type Tree = { label: string; files: Map<string, string> };

export const worktree = (): Tree => {
  const files = new Map<string, string>();
  const walk = (dir: string) => {
    for (const name of readdirSync(`${ROOT}${SRC}${dir}`) as string[]) {
      const rel = `${dir}${name}`;
      if (statSync(`${ROOT}${SRC}${rel}`).isDirectory()) walk(`${rel}/`);
      else if (SOURCE.test(name)) files.set(rel, readFileSync(`${ROOT}${SRC}${rel}`, "utf8"));
    }
  };
  walk("");
  return { label: "the working tree", files };
};

const git = (args: string[], input?: string): Bytes =>
  execFileSync("git", args, {
    cwd: ROOT,
    input,
    maxBuffer: 512 * 1024 * 1024,
    stdio: ["pipe", "pipe", "ignore"],
  }) as Bytes;

export const gitText = (args: string[]): string | null => {
  try {
    return git(args).subarray(0).toString("utf8").trim();
  } catch {
    return null;
  }
};

export const hasCommit = (rev: string): boolean =>
  gitText(["cat-file", "-e", `${rev}^{commit}`]) !== null;

export const gitTree = (rev: string, dir = SRC, kinds = SOURCE): Tree => {
  const listing = gitText(["ls-tree", "-r", "--name-only", rev, "--", dir]) ?? "";
  const paths = listing.split("\n").filter((p) => p.startsWith(dir) && kinds.test(p));
  const out = git(["cat-file", "--batch"], paths.map((p) => `${rev}:${p}\n`).join(""));
  const files = new Map<string, string>();
  let at = 0;
  for (const path of paths) {
    const end = out.indexOf(10, at);
    const header = out.subarray(at, end).toString("utf8");
    at = end + 1;
    if (header.endsWith(" missing")) continue;
    const size = Number(header.split(" ").pop());
    files.set(path.slice(dir.length), out.subarray(at, at + size).toString("utf8"));
    at += size + 1;
  }
  return { label: rev, files };
};

// The task file's recorded commits.
export const taskCommits = (): { test: string | null; feat: string | null } => {
  const dir = `${ROOT}docs/tasks/`;
  const name = (readdirSync(dir) as string[]).find((n) => n.startsWith("P9-T02-"));
  const text: string = name ? readFileSync(`${dir}${name}`, "utf8") : "";
  const field = (key: string) =>
    text.match(new RegExp(`^${key}:\\s*["']?([0-9a-f]{7,40})["']?\\s*$`, "m"))?.[1] ?? null;
  return { test: field("test_commit"), feat: field("feat_commit") };
};

export const nodeCss = (spec: string): string | null => {
  for (const base of [`${ROOT}app/ui/node_modules/`, `${ROOT}node_modules/`]) {
    if (existsSync(`${base}${spec}`)) return readFileSync(`${base}${spec}`, "utf8");
  }
  return null;
};

const STATIC =
  /(?:^|\n)\s*(?:import|export)\s+(type\s+)?([^;'"]*?)\s*from\s*["']([^"']+)["']|(?:^|\n)\s*import\s+["']([^"']+)["']/g;
const DYNAMIC = /import\(\s*["']([^"']+)["']\s*\)/g;

const resolveIn = (files: Map<string, string>, from: string, spec: string): string | null => {
  const dir = from.slice(0, from.lastIndexOf("/") + 1);
  const parts: string[] = [];
  for (const part of `${dir}${spec}`.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== "." && part !== "") parts.push(part);
  }
  const base = parts.join("/");
  const options = base.endsWith(".css")
    ? [base]
    : [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`];
  return options.find((c) => files.has(c)) ?? null;
};

const typeOnly = (
  typeWord: string | undefined,
  names: string | undefined,
  bare: string | undefined,
) => {
  if (typeWord) return true;
  if (bare || !names?.startsWith("{")) return false;
  const list = names
    .replace(/[{}]/g, "")
    .split(",")
    .map((s) => s.trim());
  return list.every((s) => s === "" || s.startsWith("type "));
};

// The stylesheets the page applies, in the order it applies them: the first chunk's in module
// order from `entry`, then each lazy chunk's as its dynamic imports are found.
export const cssOrder = (tree: Tree, entry = "main.tsx"): { name: string; text: string }[] => {
  const order: { name: string; text: string }[] = [];
  const named = new Set<string>();
  const visited = new Set<string>();
  const lazy: string[] = [];
  const addCss = (name: string, text: string | null) => {
    if (text === null || named.has(name)) return;
    named.add(name);
    order.push({ name, text });
  };
  const visit = (file: string) => {
    if (visited.has(file)) return;
    visited.add(file);
    const text = tree.files.get(file) ?? "";
    for (const m of text.matchAll(DYNAMIC)) {
      const next = (m[1] as string).startsWith(".")
        ? resolveIn(tree.files, file, m[1] as string)
        : null;
      if (next) lazy.push(next);
    }
    for (const m of text.matchAll(STATIC)) {
      const [, word, names, from, bare] = m;
      const spec = (from ?? bare) as string;
      if (typeOnly(word, names, bare) || spec.includes("?")) continue;
      if (!spec.startsWith(".")) {
        if (spec.endsWith(".css")) addCss(spec, nodeCss(spec));
        continue;
      }
      const next = resolveIn(tree.files, file, spec);
      if (!next) continue;
      if (next.endsWith(".css")) addCss(next, tree.files.get(next) ?? null);
      else visit(next);
    }
  };
  visit(entry);
  while (lazy.length > 0) visit(lazy.shift() as string);
  return order;
};

export type Decl = { prop: string; value: string; important: boolean };
export type Rule = { selector: string; decls: Decl[]; media: string[]; key: string };

type CssRule = {
  type: number;
  selectorText?: string;
  cssText: string;
  conditionText?: string;
  media?: { mediaText: string };
  cssRules?: ArrayLike<CssRule>;
  style?: ArrayLike<string> & {
    getPropertyValue(p: string): string;
    getPropertyPriority(p: string): string;
  };
};

// Style rules flattened, each with the conditions around it; `key` names the rule as written.
export const parseRules = (text: string): Rule[] => {
  const style = document.createElement("style");
  style.textContent = text;
  document.head.append(style);
  const out: Rule[] = [];
  const walk = (rules: ArrayLike<CssRule>, media: string[]) => {
    for (const rule of Array.from(rules)) {
      if (rule.type === 1 && rule.style && rule.selectorText) {
        const s = rule.style;
        const decls = Array.from(s).map((prop) => ({
          prop,
          value: s.getPropertyValue(prop).trim(),
          important: s.getPropertyPriority(prop) === "important",
        }));
        out.push({
          selector: rule.selectorText,
          decls,
          media,
          key: [...media, rule.cssText].join(" @ "),
        });
      } else if (rule.type === 4 && rule.cssRules) {
        walk(rule.cssRules, [...media, rule.media?.mediaText ?? ""]);
      } else if (rule.type === 12 && rule.cssRules) {
        walk(rule.cssRules, [...media, `@supports ${rule.conditionText ?? ""}`]);
      }
    }
  };
  walk((style.sheet as unknown as { cssRules: ArrayLike<CssRule> }).cssRules, []);
  style.remove();
  return out;
};

export const splitTop = (s: string): string[] => {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === "\\") i++;
    else if (c === "(" || c === "[") depth++;
    else if (c === ")" || c === "]") depth--;
    else if (c === "," && depth === 0) {
      parts.push(s.slice(start, i).trim());
      start = i + 1;
    }
  }
  parts.push(s.slice(start).trim());
  return parts.filter((p) => p !== "");
};

const IDENT = /[\w\-\u00a0-\uffff]/;
const skipIdent = (s: string, i: number) => {
  let at = i;
  while (at < s.length && (IDENT.test(s[at] as string) || s[at] === "\\"))
    at += s[at] === "\\" ? 2 : 1;
  return at;
};
const skipGroup = (s: string, i: number, open: string, close: string) => {
  let depth = 0;
  for (let at = i; at < s.length; at++) {
    if (s[at] === "\\") at++;
    else if (s[at] === open) depth++;
    else if (s[at] === close && --depth === 0) return at + 1;
  }
  return s.length;
};

const LEGACY_PSEUDO_ELEMENTS = ["before", "after", "first-line", "first-letter"];
const TAKES_MOST = ["is", "not", "has", "matches", "-webkit-any", "-moz-any"];

// Selector specificity as one comparable number (a, b and c below 1,000 each).
export const specificity = (sel: string): number => {
  let a = 0;
  let b = 0;
  let c = 0;
  const most = (list: string) => Math.max(0, ...splitTop(list).map(specificity));
  const add = (n: number) => {
    a += Math.floor(n / 1e6);
    b += Math.floor(n / 1e3) % 1e3;
    c += n % 1e3;
  };
  let i = 0;
  while (i < sel.length) {
    const ch = sel[i] as string;
    if (ch === "\\") i += 2;
    else if (ch === "#") {
      a++;
      i = skipIdent(sel, i + 1);
    } else if (ch === ".") {
      b++;
      i = skipIdent(sel, i + 1);
    } else if (ch === "[") {
      b++;
      i = skipGroup(sel, i, "[", "]");
    } else if (ch === ":" && sel[i + 1] === ":") {
      c++;
      i = skipIdent(sel, i + 2);
      if (sel[i] === "(") i = skipGroup(sel, i, "(", ")");
    } else if (ch === ":") {
      const start = i + 1;
      i = skipIdent(sel, start);
      const name = sel.slice(start, i).toLowerCase();
      let arg: string | null = null;
      if (sel[i] === "(") {
        const end = skipGroup(sel, i, "(", ")");
        arg = sel.slice(i + 1, end - 1);
        i = end;
      }
      if (LEGACY_PSEUDO_ELEMENTS.includes(name)) c++;
      else if (name === "where") continue;
      else if (TAKES_MOST.includes(name) && arg !== null) add(most(arg));
      else if (/^nth-(last-)?child$/.test(name) && arg && / of /i.test(arg)) {
        b++;
        add(most(arg.slice(arg.search(/ of /i) + 4)));
      } else b++;
    } else if (IDENT.test(ch)) {
      c++;
      i = skipIdent(sel, i);
    } else i++;
  }
  return a * 1e6 + b * 1e3 + c;
};

const PSEUDO_AT_END = /(::?(?:before|after|first-line|first-letter)|::[\w-]+(?:\([^)]*\))?)\s*$/i;

// A selector part split into the element it matches and the pseudo-element it styles.
export const splitPseudo = (part: string): { base: string; pseudo: string } => {
  const m = part.match(PSEUDO_AT_END);
  if (!m || m.index === undefined) return { base: part, pseudo: "" };
  let base = part.slice(0, m.index);
  if (base.trim() === "" || /[\s>+~]$/.test(base)) base = `${base}*`;
  return { base: base.trim(), pseudo: (m[1] as string).replace(/^:+/, "").toLowerCase() };
};

const ENGAGED = /:(hover|focus|focus-visible|focus-within|active)(?![\w-])/g;
export const engage = (sel: string) => sel.replace(ENGAGED, ":is(*)");

export type Env = { width: number; height: number; dark: boolean };

const px = (v: string): number | null => {
  const m = v.trim().match(/^(-?[\d.]+)(px|em|rem)?$/);
  if (!m) return null;
  return Number(m[1]) * (m[2] === "em" || m[2] === "rem" ? 16 : 1);
};

const compare = (left: number, op: string, right: number) =>
  op === "<"
    ? left < right
    : op === "<="
      ? left <= right
      : op === ">"
        ? left > right
        : op === ">="
          ? left >= right
          : left === right;

const feature = (name: string, value: string | null, env: Env): boolean => {
  const size = (axis: "width" | "height") => (axis === "width" ? env.width : env.height);
  const m = name.match(/^(min-|max-)?(width|height)$/);
  if (m && value !== null) {
    const n = px(value);
    if (n === null) return false;
    const have = size(m[2] as "width" | "height");
    return m[1] === "min-" ? have >= n : m[1] === "max-" ? have <= n : have === n;
  }
  const want: Record<string, string> = {
    "prefers-color-scheme": env.dark ? "dark" : "light",
    "prefers-reduced-motion": "no-preference",
    "prefers-contrast": "no-preference",
    "forced-colors": "none",
    hover: "hover",
    "any-hover": "hover",
    pointer: "fine",
    "any-pointer": "fine",
    orientation: env.width > env.height ? "landscape" : "portrait",
  };
  if (value === null)
    return ["hover", "any-hover", "pointer", "any-pointer", "color"].includes(name);
  return want[name] === value;
};

const partTrue = (part: string, env: Env): boolean => {
  if (part === "screen" || part === "all") return true;
  if (!part.startsWith("(")) return false;
  const inner = part.replace(/^\(|\)$/g, "").trim();
  const colon = inner.match(/^([a-z-]+)\s*:\s*(.+)$/);
  if (colon) return feature(colon[1] as string, (colon[2] as string).trim(), env);
  const range = inner.match(/^(width|height)\s*(<=|>=|<|>|=)\s*(\S+)$/);
  if (range) {
    const n = px(range[3] as string);
    return (
      n !== null && compare(range[1] === "width" ? env.width : env.height, range[2] as string, n)
    );
  }
  const flipped = inner.match(/^(\S+)\s*(<=|>=|<|>)\s*(width|height)$/);
  if (flipped) {
    const n = px(flipped[1] as string);
    return (
      n !== null &&
      compare(n, flipped[2] as string, flipped[3] === "width" ? env.width : env.height)
    );
  }
  return /^[a-z-]+$/.test(inner) && feature(inner, null, env);
};

const queryTrue = (raw: string, env: Env): boolean => {
  let q = raw.trim().toLowerCase();
  const negated = q.startsWith("not ");
  if (negated) q = q.slice(4);
  q = q.replace(/^only\s+/, "");
  const ok = q.split(/\s+and\s+/).every((p) => partTrue(p.trim(), env));
  return negated ? !ok : ok;
};

export const mediaTrue = (conditions: string[], env: Env): boolean =>
  conditions.every((c) => c.startsWith("@supports") || splitTop(c).some((q) => queryTrue(q, env)));

const SIDES = ["top", "right", "bottom", "left"];
const LOGICAL: Record<string, string[]> = {
  "inline-start": ["left"],
  "inline-end": ["right"],
  "block-start": ["top"],
  "block-end": ["bottom"],
  inline: ["left", "right"],
  block: ["top", "bottom"],
};
const RADIUS: Record<string, string> = {
  "start-start": "top-left",
  "start-end": "top-right",
  "end-start": "bottom-left",
  "end-end": "bottom-right",
};
const GROUPS: Record<string, string[]> = {
  background: ["color", "image", "position", "size", "repeat", "attachment", "origin", "clip"].map(
    (k) => `background-${k}`,
  ),
  font: [
    "font-style",
    "font-variant",
    "font-weight",
    "font-stretch",
    "font-size",
    "line-height",
  ].concat("font-family"),
  flex: ["flex-grow", "flex-shrink", "flex-basis"],
  "flex-flow": ["flex-direction", "flex-wrap"],
  gap: ["row-gap", "column-gap"],
  "grid-gap": ["row-gap", "column-gap"],
  "grid-row-gap": ["row-gap"],
  "grid-column-gap": ["column-gap"],
  "grid-template": ["grid-template-rows", "grid-template-columns", "grid-template-areas"],
  grid: ["grid-template-rows", "grid-template-columns", "grid-template-areas"].concat(
    "grid-auto-rows",
    "grid-auto-columns",
    "grid-auto-flow",
  ),
  "grid-area": ["grid-row-start", "grid-column-start", "grid-row-end", "grid-column-end"],
  "grid-row": ["grid-row-start", "grid-row-end"],
  "grid-column": ["grid-column-start", "grid-column-end"],
  overflow: ["overflow-x", "overflow-y"],
  outline: ["outline-width", "outline-style", "outline-color"],
  transition: ["property", "duration", "timing-function", "delay", "behavior"].map(
    (k) => `transition-${k}`,
  ),
  animation: ["name", "duration", "timing-function", "delay", "iteration-count", "direction"]
    .concat("fill-mode", "play-state")
    .map((k) => `animation-${k}`),
  "list-style": ["list-style-type", "list-style-position", "list-style-image"],
  "text-decoration": ["line", "style", "color", "thickness"].map((k) => `text-decoration-${k}`),
  "place-items": ["align-items", "justify-items"],
  "place-content": ["align-content", "justify-content"],
  "place-self": ["align-self", "justify-self"],
  columns: ["column-width", "column-count"],
  "inline-size": ["width"],
  "block-size": ["height"],
  "min-inline-size": ["min-width"],
  "max-inline-size": ["max-width"],
  "min-block-size": ["min-height"],
  "max-block-size": ["max-height"],
  "border-radius": ["top-left", "top-right", "bottom-right", "bottom-left"].map(
    (c) => `border-${c}-radius`,
  ),
};

// The longhands a declared property sets, logical ones as a left-to-right page lays them out.
export const longhands = (prop: string): string[] => {
  if (prop.startsWith("--")) return [prop];
  const group = GROUPS[prop];
  if (group) return group;
  for (const box of ["margin", "padding", "scroll-margin", "scroll-padding", "inset"]) {
    const side = (s: string) => (box === "inset" ? s : `${box}-${s}`);
    if (prop === box) return SIDES.map(side);
    const rest = prop.startsWith(`${box}-`) ? prop.slice(box.length + 1) : "";
    if (LOGICAL[rest]) return (LOGICAL[rest] as string[]).map(side);
  }
  const radius = prop.match(/^border-(start|end)-(start|end)-radius$/);
  if (radius) return [`border-${RADIUS[`${radius[1]}-${radius[2]}`]}-radius`];
  const keys = ["width", "style", "color"];
  if (prop === "border") return SIDES.flatMap((s) => keys.map((k) => `border-${s}-${k}`));
  const all = prop.match(/^border-(width|style|color)$/);
  if (all) return SIDES.map((s) => `border-${s}-${all[1]}`);
  const m = prop.match(
    /^border-(top|right|bottom|left|inline-start|inline-end|block-start|block-end|inline|block)(?:-(width|style|color))?$/,
  );
  if (m) {
    const sides = LOGICAL[m[1] as string] ?? [m[1] as string];
    return sides.flatMap((s) => (m[2] ? [m[2]] : keys).map((k) => `border-${s}-${k}`));
  }
  return [prop];
};

type Hit = { rule: number; pseudo: string; spec: number };

const lastCompound = (sel: string): string => {
  let depth = 0;
  let start = 0;
  for (let i = 0; i < sel.length; i++) {
    const c = sel[i];
    if (c === "\\") i++;
    else if (c === "(" || c === "[") depth++;
    else if (c === ")" || c === "]") depth--;
    else if (depth === 0 && (c === " " || c === ">" || c === "+" || c === "~")) start = i + 1;
  }
  return sel.slice(start);
};

type Part = {
  pseudo: string;
  spec: number;
  base: string;
  engaged: string;
  classes: string[];
  id: string | null;
  tag: string | null;
};

// What an element must carry for the selector's last compound to match it.
const needs = (sel: string): Pick<Part, "classes" | "id" | "tag"> => {
  let compound = lastCompound(sel);
  if (compound.includes("\\")) return { classes: [], id: null, tag: null };
  while (/\([^()]*\)/.test(compound)) compound = compound.replace(/\([^()]*\)/g, "");
  compound = compound.replace(/\[[^\]]*\]/g, "");
  const classes = [...compound.matchAll(/\.([\w-]+)/g)].map((m) => m[1] as string);
  const id = compound.match(/#([\w-]+)/)?.[1] ?? null;
  const tag = compound.match(/^([a-zA-Z][\w-]*)/)?.[1]?.toLowerCase() ?? null;
  return { classes, id, tag };
};

const PARTS = new WeakMap<Rule, Part[]>();
const partsOf = (rule: Rule): Part[] => {
  const known = PARTS.get(rule);
  if (known) return known;
  const parts = splitTop(rule.selector).map((part) => {
    const { base, pseudo } = splitPseudo(part);
    return { pseudo, spec: specificity(part), base, engaged: engage(base), ...needs(base) };
  });
  PARTS.set(rule, parts);
  return parts;
};

const matches = (el: Element, part: Part, engaged: boolean, cache: Map<string, boolean>) => {
  if (part.tag && el.localName.toLowerCase() !== part.tag) return false;
  if (part.id && el.id !== part.id) return false;
  for (const c of part.classes) if (!el.classList.contains(c)) return false;
  const sel = engaged ? part.engaged : part.base;
  const known = cache.get(sel);
  if (known !== undefined) return known;
  let yes = false;
  try {
    yes = el.matches(sel);
  } catch {
    yes = false;
  }
  cache.set(sel, yes);
  return yes;
};

export const hitsOf = (
  el: Element,
  rules: Rule[],
  engaged: boolean,
  cache: Map<string, boolean>,
): Hit[] => {
  const hits: Hit[] = [];
  rules.forEach((rule, index) => {
    const best = new Map<string, number>();
    for (const part of partsOf(rule)) {
      if (!matches(el, part, engaged, cache)) continue;
      if ((best.get(part.pseudo) ?? -1) < part.spec) best.set(part.pseudo, part.spec);
    }
    for (const [pseudo, spec] of best) hits.push({ rule: index, pseudo, spec });
  });
  return hits;
};

const after = (a: number[], b: number[]): boolean => {
  for (let i = 0; i < a.length; i++) {
    if ((a[i] as number) !== (b[i] as number)) return (a[i] as number) > (b[i] as number);
  }
  return false;
};

// The declaration that wins each longhand, keyed "<pseudo-element>|<longhand>".
export const winners = (hits: Hit[], rules: Rule[], env: Env): Map<string, string> => {
  const won = new Map<string, { key: number[]; text: string }>();
  for (const hit of hits) {
    const rule = rules[hit.rule] as Rule;
    if (!mediaTrue(rule.media, env)) continue;
    rule.decls.forEach((d, at) => {
      const key = [d.important ? 1 : 0, hit.spec, hit.rule, at];
      const text = `${d.prop}: ${d.value}${d.important ? " !important" : ""}`;
      for (const lh of longhands(d.prop)) {
        const slot = `${hit.pseudo}|${lh}`;
        const was = won.get(slot);
        if (!was || after(key, was.key)) won.set(slot, { key, text });
      }
    });
  }
  return new Map([...won].map(([slot, w]) => [slot, w.text]));
};

export const ENVS: Env[] = [400, 800, 1280].flatMap((width) => [
  { width, height: 800, dark: false },
  { width, height: 800, dark: true },
]);
