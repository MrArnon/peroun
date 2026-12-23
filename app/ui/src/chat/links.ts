import { resolvePath } from "../api";

export type PathRef = { path: string; line: number | null };

export function parsePathRef(text: string): PathRef {
  const m = /^(.+?):(\d+)(?::\d+)?$/.exec(text);
  return m ? { path: m[1], line: Number(m[2]) } : { path: text, line: null };
}

export const MAX_LINKS_PER_MESSAGE = 50;
const MAX_TOKEN = 1024;
const LEAD = /^[("'`[<{]+/;
const TRAIL = /[.,;:!?)\]}"'`>]+$/;
const SCHEME = /^[a-z][a-z0-9+.-]+:/i;
const EXTENSION = /[^/\\.]\.[a-z][a-z0-9_-]{0,9}$/i;
const UNSAFE = /[*?|<>"]/;

export type PathToken = { start: number; end: number; text: string };

function pathLike(token: string): boolean {
  if (token.length > MAX_TOKEN || UNSAFE.test(token) || !/[a-z]/i.test(token)) return false;
  const { path } = parsePathRef(token);
  if (SCHEME.test(path) || token.startsWith("www.") || /\/\/|^\\\\/.test(token)) return false;
  if (token.indexOf("@") > 0) return false;
  return path.includes("/") || path.includes("\\") || EXTENSION.test(path);
}

export function pathTokens(text: string): PathToken[] {
  const out: PathToken[] = [];
  for (const m of text.matchAll(/\S+/g)) {
    const raw = m[0];
    const lead = LEAD.exec(raw)?.[0].length ?? 0;
    const token = raw.slice(lead).replace(TRAIL, "");
    if (token && pathLike(token)) {
      const start = (m.index ?? 0) + lead;
      out.push({ start, end: start + token.length, text: token });
    }
  }
  return out;
}

export function findPathCandidates(text: string): string[] {
  return pathTokens(text).map((t) => t.text);
}

const MAX_CACHED = 2000;
const NULL_TTL_MS = 5000;
const PARALLEL = 4;
type Entry = { abs: string | null; at: number };
const settled = new Map<string, Entry>();
const inflight = new Map<string, Promise<string | null>>();
const forgetters = new Map<string, Set<() => void>>();
const waiting: (() => void)[] = [];
let running = 0;

const cacheKey = (cwd: string, path: string) => `${cwd}\u0000${path}`;

function lookup(key: string): string | null | undefined {
  const hit = settled.get(key);
  if (!hit) return undefined;
  if (hit.abs === null && Date.now() - hit.at > NULL_TTL_MS) {
    settled.delete(key);
    return undefined;
  }
  return hit.abs;
}

export function cachedPath(cwd: string, path: string): string | null | undefined {
  return lookup(cacheKey(cwd, path));
}

function store(key: string, abs: string | null) {
  if (abs === null && settled.get(key)?.abs) return;
  settled.delete(key);
  if (settled.size >= MAX_CACHED) settled.delete(settled.keys().next().value as string);
  settled.set(key, { abs, at: Date.now() });
}

/** Drops what is known about the path, so every link showing it resolves again. */
export function forgetPath(cwd: string, path: string) {
  const key = cacheKey(cwd, path);
  settled.delete(key);
  for (const cb of forgetters.get(key) ?? []) cb();
}

export function onForget(cwd: string, path: string, cb: () => void): () => void {
  const key = cacheKey(cwd, path);
  const set = forgetters.get(key) ?? new Set();
  set.add(cb);
  forgetters.set(key, set);
  return () => {
    set.delete(cb);
    if (set.size === 0) forgetters.delete(key);
  };
}

function next() {
  if (running >= PARALLEL) return;
  const job = waiting.shift();
  if (job) {
    running++;
    job();
  }
}

/**
 * Resolves (cwd, path) a few calls at a time. Found paths are kept; misses only briefly, and
 * `fresh` skips a remembered miss, for a file that may have just been written.
 */
export function resolveCached(cwd: string, path: string, fresh = false): Promise<string | null> {
  const key = cacheKey(cwd, path);
  const hit = lookup(key);
  if (hit || (hit === null && !fresh)) return Promise.resolve(hit);
  const pending = inflight.get(key);
  if (pending && !fresh) return pending;
  const p = new Promise<string | null>((done) => {
    waiting.push(() => {
      Promise.resolve()
        .then(() => resolvePath(cwd, path))
        .then(
          (abs) => {
            store(key, abs);
            return abs;
          },
          () => null,
        )
        .then((abs) => {
          if (inflight.get(key) === p) inflight.delete(key);
          running--;
          next();
          done(abs);
        });
    });
    next();
  });
  inflight.set(key, p);
  return p;
}
