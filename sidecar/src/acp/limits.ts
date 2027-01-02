import {
  AGENT_ENV_PREFIX,
  JWT_RUN,
  MASK,
  MIN_MASKED_VALUE_CHARS,
  OPAQUE_WORD,
  SIDECAR_LOADER_VARS,
  TOKEN_SHAPES,
} from "./types.js";

const isHigh = (unit: number) => unit >= 0xd800 && unit <= 0xdbff;
const isLow = (unit: number) => unit >= 0xdc00 && unit <= 0xdfff;

/** The width in UTF-16 units of the character at `i`: 2 for a surrogate pair, else 1. */
const unitsAt = (text: string, i: number) =>
  isHigh(text.charCodeAt(i)) && i + 1 < text.length && isLow(text.charCodeAt(i + 1)) ? 2 : 1;

/**
 * A flat copy of `text`. A slice or a replacement keeps its whole source string alive, so a short
 * string kept from a large message is copied; JSON keeps lone surrogates as they are.
 */
export const detach = (text: string): string => JSON.parse(JSON.stringify(text)) as string;

/** The first `maxChars` characters (code points), never half a surrogate pair. */
export function cut(text: string, maxChars: number): string {
  if (text.length <= maxChars) return text;
  let i = 0;
  for (let n = 0; n < maxChars && i < text.length; n++) i += unitsAt(text, i);
  return i === text.length ? text : detach(text.slice(0, i));
}

/** The longest prefix of at most `maxBytes` UTF-8 bytes that ends at a character boundary. */
export function cutBytes(text: string, maxBytes: number): string {
  if (text.length * 3 <= maxBytes) return text;
  let i = 0;
  let bytes = 0;
  while (i < text.length) {
    const width = unitsAt(text, i);
    const unit = text.charCodeAt(i);
    // A lone surrogate is written as U+FFFD, three bytes.
    const size = width === 2 ? 4 : unit < 0x80 ? 1 : unit < 0x800 ? 2 : 3;
    if (bytes + size > maxBytes) break;
    bytes += size;
    i += width;
  }
  return i === text.length ? text : detach(text.slice(0, i));
}

// biome-ignore lint/suspicious/noControlCharactersInRegex: C0 but tab and newline, DEL and C1
const CONTROL = /[\u0000-\u0008\u000B-\u001F\u007F-\u009F]/g;

export function clean(text: string): string {
  const out = text.replace(CONTROL, "");
  return out.length === text.length ? text : detach(out);
}

/** The most characters masked in one pass; the token shapes overflow the regexp stack on more. */
export const MAX_MASKED_CHARS = 1_048_576;
export const MAX_AUTH_ARGS = 32;
export const MAX_AUTH_ARG_CHARS = 4_096;
export const MAX_AUTH_ENV = 64;
const SESSION_MARKER = "PEROUN_SESSION";
/** Room past a cut for a token shape that starts before it. */
const MASK_MARGIN_CHARS = 4_096;

/**
 * Every environment value long enough to be a secret, then every token shape, as `MASK`. Past
 * `MAX_MASKED_CHARS` only a head is kept: the text two heads `margin` apart mask alike, then `MASK`.
 */
export function maskSecrets(text: string, env: NodeJS.ProcessEnv): string {
  if (text.length <= MAX_MASKED_CHARS) return maskAll(text, env);
  let longest = 0;
  for (const v of Object.values(env))
    if (typeof v === "string") longest = Math.max(longest, v.length);
  const margin = longest + MASK_MARGIN_CHARS;
  if (margin >= MAX_MASKED_CHARS) return MASK;
  const long = maskAll(text.slice(0, MAX_MASKED_CHARS), env);
  const short = maskAll(text.slice(0, MAX_MASKED_CHARS - margin), env);
  let end = 0;
  while (end < short.length && short.charCodeAt(end) === long.charCodeAt(end)) end++;
  if (end > 0 && isHigh(long.charCodeAt(end - 1))) end--;
  const kept = long.slice(0, end);
  return kept.endsWith(MASK) ? kept : kept + MASK;
}

function maskAll(text: string, env: NodeJS.ProcessEnv): string {
  const values = [
    ...new Set(
      Object.values(env).filter(
        (v): v is string => typeof v === "string" && [...v].length >= MIN_MASKED_VALUE_CHARS,
      ),
    ),
  ].sort((a, b) => b.length - a.length);
  let out = text;
  for (const value of values) out = out.replaceAll(value, MASK);
  for (const shape of TOKEN_SHAPES) {
    const refine = REFINE.get(shape);
    out = refine ? out.replace(shape, refine) : out.replace(shape, MASK);
  }
  return out;
}

const JWT_PART_CHARS = 8;

const isTokenChar = (u: number) =>
  (u >= 0x30 && u <= 0x39) ||
  (u >= 0x41 && u <= 0x5a) ||
  (u >= 0x61 && u <= 0x7a) ||
  u === 0x5f ||
  u === 0x2d;

/** Each token in a run of `JWT_RUN`, masked in one pass. */
function maskJwtRun(run: string): string {
  const runEnd = (from: number) => {
    let j = from;
    while (j < run.length && isTokenChar(run.charCodeAt(j))) j++;
    return j;
  };
  const part = (from: number) => {
    const end = runEnd(from);
    return end - from >= JWT_PART_CHARS ? end : -1;
  };
  let out = "";
  let kept = 0;
  let i = 0;
  for (;;) {
    const p = run.indexOf("eyJ", i);
    if (p < 0) break;
    if (p > 0 && run[p - 1] !== "-" && run[p - 1] !== ".") {
      i = p + 1;
      continue;
    }
    const a = runEnd(p + 3);
    const b = a - (p + 3) >= JWT_PART_CHARS && run[a] === "." ? part(a + 1) : -1;
    const c = b >= 0 && run[b] === "." ? part(b + 1) : -1;
    if (c < 0) {
      // A later start before `a` shares this one's last two parts and has a shorter first one.
      i = a;
      continue;
    }
    out += run.slice(kept, p) + MASK;
    kept = i = c;
  }
  return out + run.slice(kept);
}

const REFINE = new Map<RegExp, (match: string) => string>([
  [JWT_RUN, maskJwtRun],
  [OPAQUE_WORD, (w) => (/\d/.test(w) && /[A-Za-z]/.test(w) ? MASK : w)],
]);

const windows = process.platform === "win32";
const same = (a: string, b: string) => (windows ? a.toUpperCase() === b.toUpperCase() : a === b);

/** The agent's environment: the loader variables the core moved for the sidecar, back. */
export function agentEnv(env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  const out: NodeJS.ProcessEnv = {};
  const restored: [string, string | undefined][] = [];
  for (const [name, value] of Object.entries(env)) {
    const prefixed = same(name.slice(0, AGENT_ENV_PREFIX.length), AGENT_ENV_PREFIX);
    if (!prefixed) {
      out[name] = value;
      continue;
    }
    const rest = name.slice(AGENT_ENV_PREFIX.length);
    const loader = SIDECAR_LOADER_VARS.find((v) => same(v, rest));
    if (loader) restored.push([loader, value]);
  }
  for (const [name, value] of restored) {
    for (const key of Object.keys(out)) if (same(key, name)) delete out[key];
    out[name] = value;
  }
  // Marks an agent Peroun started, so its hooks tell it from one in a terminal.
  for (const key of Object.keys(out)) if (same(key, SESSION_MARKER)) delete out[key];
  out[SESSION_MARKER] = "1";
  return out;
}

export type ConnectionVars = {
  env?: Record<string, string>;
  unset?: string[];
  unsetPrefixes?: string[];
};

/** `agentEnv`, then a connection's names and prefixes removed, then its variables set. */
export function launchEnv(
  env: NodeJS.ProcessEnv,
  vars: ConnectionVars,
  windows = process.platform === "win32",
): NodeJS.ProcessEnv {
  const out = agentEnv(env);
  const eq = (a: string, b: string) => (windows ? a.toUpperCase() === b.toUpperCase() : a === b);
  const unset = vars.unset ?? [];
  const prefixes = vars.unsetPrefixes ?? [];
  const removed = (name: string) =>
    unset.some((u) => eq(name, u)) ||
    prefixes.some((p) => p !== "" && name.length >= p.length && eq(name.slice(0, p.length), p));
  for (const key of Object.keys(out)) if (removed(key)) delete out[key];
  for (const [name, value] of Object.entries(vars.env ?? {})) {
    for (const key of Object.keys(out)) if (eq(key, name)) delete out[key];
    out[name] = value;
  }
  return out;
}
