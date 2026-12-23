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
  if (SCHEME.test(token) || token.startsWith("www.") || /\/\/|^\\\\/.test(token)) return false;
  if (token.indexOf("@") > 0) return false;
  const { path } = parsePathRef(token);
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
const PARALLEL = 4;
const settled = new Map<string, string | null>();
const inflight = new Map<string, Promise<string | null>>();
const waiting: (() => void)[] = [];
let running = 0;

const cacheKey = (cwd: string, path: string) => `${cwd}\u0000${path}`;

export function cachedPath(cwd: string, path: string): string | null | undefined {
  return settled.get(cacheKey(cwd, path));
}

function next() {
  if (running >= PARALLEL) return;
  const job = waiting.shift();
  if (job) {
    running++;
    job();
  }
}

/** Resolves each (cwd, path) once per app run, a few calls at a time. */
export function resolveCached(cwd: string, path: string): Promise<string | null> {
  const key = cacheKey(cwd, path);
  const hit = settled.get(key);
  if (hit !== undefined) return Promise.resolve(hit);
  const pending = inflight.get(key);
  if (pending) return pending;
  const p = new Promise<string | null>((done) => {
    waiting.push(() => {
      Promise.resolve()
        .then(() => resolvePath(cwd, path))
        .then(
          (abs) => {
            if (settled.size >= MAX_CACHED) settled.delete(settled.keys().next().value as string);
            settled.set(key, abs);
            return abs;
          },
          () => null,
        )
        .then((abs) => {
          inflight.delete(key);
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
