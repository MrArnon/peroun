import { linkSpans } from "./FileLink";

export {
  cachedPath,
  forgetPath,
  linkSpans,
  MAX_LINKS_PER_MESSAGE,
  onForget,
  type PathRef,
  parsePathRef,
  resolveCached,
} from "./FileLink";

export type LinkTarget = { path: string; line: number | null };

const MAX_TARGET_BYTES = 4096;
const LINE_SUFFIX = /(?::(\d+)(?::\d+)?|#L(\d+)(?:C\d+)?(?:-L\d+(?:C\d+)?)?)$/;
const SCHEME = /^([a-z][a-z0-9+.-]*):/i;
const ESCAPED_SEPARATOR = /%(?:2f|5c|00)/i;
const FILE_URL = /^file:\/\/([^/]*)(\/[^?#]*)/i;

type System = "mac" | "windows" | "linux";

const system = (): System => {
  const id = navigator.platform || navigator.userAgent;
  return /Mac|iPhone|iPad/.test(id) ? "mac" : /Win/.test(id) ? "windows" : "linux";
};

// A run of escapes is decoded together, so multi-byte characters survive; a broken run stays.
const decodeOnce = (text: string) =>
  text.replace(/(?:%[0-9a-f]{2})+/gi, (run) => {
    try {
      return decodeURIComponent(run);
    } catch {
      return run;
    }
  });

export function parseLinkTarget(href: string, platform: System = system()): LinkTarget | null {
  if (!href || href.includes("\0") || ESCAPED_SEPARATOR.test(href)) return null;
  const suffix = LINE_SUFFIX.exec(href);
  let raw = suffix ? href.slice(0, suffix.index) : href;
  const line = suffix ? Number(suffix[1] ?? suffix[2]) : null;
  const scheme = SCHEME.exec(raw)?.[1];
  // One letter before the colon is a drive, not a scheme.
  if (scheme && scheme.length > 1) {
    const url = FILE_URL.exec(raw);
    if (scheme.toLowerCase() !== "file" || !url) return null;
    const host = url[1].toLowerCase();
    const remote = host !== "" && host !== "localhost";
    raw = url[2];
    if (platform === "windows") {
      if (remote) raw = `//${host}${raw}`;
      else if (/^\/[a-z]:/i.test(raw)) raw = raw.slice(1);
      raw = raw.replace(/\//g, "\\");
    } else if (remote) return null;
  }
  const path = decodeOnce(raw);
  if (!path || /^[#?]/.test(path) || new TextEncoder().encode(path).length > MAX_TARGET_BYTES) {
    return null;
  }
  return { path, line };
}

/** The decoded path with its line, in the form `parsePathRef` reads. */
export function targetRef(target: LinkTarget): string {
  return target.line === null ? target.path : `${target.path}:${target.line}`;
}

const FILE_TOKEN = /^file:\/\//i;

/** `path`: the decoded form of a `file:` URL token, with its line as `parsePathRef` reads it. */
export type PathToken = { start: number; end: number; text: string; path?: string };

export function pathTokens(text: string): PathToken[] {
  return linkSpans(text).flatMap((t) => {
    if (!FILE_TOKEN.test(t.text)) return [t];
    const target = parseLinkTarget(t.text);
    return target ? [{ ...t, path: targetRef(target) }] : [];
  });
}

export function findPathCandidates(text: string): string[] {
  return linkSpans(text)
    .filter((t) => !FILE_TOKEN.test(t.text))
    .map((t) => t.text);
}
