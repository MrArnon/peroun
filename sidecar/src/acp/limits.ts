import {
  AGENT_ENV_PREFIX,
  MASK,
  MIN_MASKED_VALUE_CHARS,
  SIDECAR_LOADER_VARS,
  TOKEN_SHAPES,
} from "./types.js";

const isHigh = (unit: number) => unit >= 0xd800 && unit <= 0xdbff;
const isLow = (unit: number) => unit >= 0xdc00 && unit <= 0xdfff;

/** The width in UTF-16 units of the character at `i`: 2 for a surrogate pair, else 1. */
const unitsAt = (text: string, i: number) =>
  isHigh(text.charCodeAt(i)) && i + 1 < text.length && isLow(text.charCodeAt(i + 1)) ? 2 : 1;

/** The first `maxChars` characters (code points), never half a surrogate pair. */
export function cut(text: string, maxChars: number): string {
  if (text.length <= maxChars) return text;
  let i = 0;
  for (let n = 0; n < maxChars && i < text.length; n++) i += unitsAt(text, i);
  return text.slice(0, i);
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
  return text.slice(0, i);
}

// biome-ignore lint/suspicious/noControlCharactersInRegex: C0 but tab and newline, DEL and C1
const CONTROL = /[\u0000-\u0008\u000B-\u001F\u007F-\u009F]/g;

export function clean(text: string): string {
  return text.replace(CONTROL, "");
}

/** Every environment value long enough to be a secret, then every token shape, as `MASK`. */
export function maskSecrets(text: string, env: NodeJS.ProcessEnv): string {
  const values = [
    ...new Set(
      Object.values(env).filter(
        (v): v is string => typeof v === "string" && [...v].length >= MIN_MASKED_VALUE_CHARS,
      ),
    ),
  ].sort((a, b) => b.length - a.length);
  let out = text;
  for (const value of values) out = out.replaceAll(value, MASK);
  for (const shape of TOKEN_SHAPES) out = out.replace(shape, MASK);
  return out;
}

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
  return out;
}
