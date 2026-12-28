import { type ViewerFile, viewerClose } from "../../api";
import { withCsp } from "../frame/srcdoc";
import { viewerBytes, viewerOpenRelative, viewerText } from "../viewerApi";
import { type CssRef, cssRefs } from "./cssUrls";
import {
  HTML_CSS_MAX,
  HTML_FILE_MAX,
  HTML_FILES_MAX,
  HTML_FILES_TOTAL,
  HTML_IMPORT_DEPTH,
  HTML_READS_AT_ONCE,
  HTML_SRCDOC_MAX,
} from "./limits";

export type Skip = "outside" | "large" | "missing";
export type Inlined = {
  html: string | null;
  loaded: number;
  skipped: Record<Skip, string[]>;
  tooLarge: boolean;
};
type Mode = "css" | "image" | "font";

const REFUSED = "cannot open this file here";
const TOO_LARGE = new Error("too large to show with its files");
const SCHEME = /^[a-zA-Z][a-zA-Z0-9+.-]*:/;
const FONTS: Record<string, string> = {
  woff2: "font/woff2",
  woff: "font/woff",
  ttf: "font/ttf",
  otf: "font/otf",
};
const ext = (path: string) => path.slice(path.lastIndexOf(".") + 1).toLowerCase();
const dirOf = (path: string) => path.slice(0, path.lastIndexOf("/") + 1);
const modeOf = (path: string): Mode => (FONTS[ext(path)] ? "font" : "image");
// Opens past this many are skipped unread, so a page of unreadable names cannot ask without end.
const probesMax = () => HTML_FILES_MAX * 4;

/** The path a reference names, or null when it is not a file beside the page. */
export function target(raw: string): string | null {
  // As the URL parser reads it: ends trimmed, tabs and newlines dropped, backslash as slash.
  const s = raw
    .replace(/^[\0- ]+|[\0- ]+$/g, "")
    .replace(/[\t\n\r]/g, "")
    .replace(/\\/g, "/");
  if (!s || s.startsWith("#") || s.startsWith("//") || SCHEME.test(s)) return null;
  const path = s.replace(/[?#][\s\S]*$/, "");
  if (!path) return null;
  try {
    return decodeURIComponent(path);
  } catch {
    return path;
  }
}

export function join(dir: string, ref: string): string {
  if (ref.startsWith("/")) return ref;
  const out: string[] = [];
  for (const part of (dir + ref).split("/")) {
    if (part === "" || part === ".") continue;
    if (part === ".." && out.length > 0 && out.at(-1) !== "..") out.pop();
    else out.push(part);
  }
  return out.join("/");
}

function base64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(binary);
}

const escapeStyle = (css: string) => css.replace(/<\/style/gi, (m) => `<\\/${m.slice(2)}`);

class Loader {
  loaded = new Set<string>();
  skipped: Record<Skip, Set<string>> = { outside: new Set(), large: new Set(), missing: new Set() };
  private cache = new Map<string, Promise<string | null>>();
  private done = new Map<string, string | null>();
  private waiting: (() => void)[] = [];
  private active = 0;
  private count = 0;
  private total = 0;
  private probes = 0;
  private work = 0;
  private placed = 0;
  private order: Promise<void> = Promise.resolve();

  // relative: the page's path from the root, which tells a missing file from one outside it.
  constructor(
    private root: string,
    private relative: string | null,
  ) {}

  load(path: string, mode: Mode): Promise<string | null> {
    const key = `${mode === "css" ? "t" : "b"}:${path}`;
    let found = this.cache.get(key);
    if (!found) {
      found = this.read(path, mode)
        .catch(() => null)
        .then((value) => {
          this.done.set(key, value);
          return value;
        });
      this.cache.set(key, found);
    }
    return found;
  }

  /** What a finished load gave. */
  value(path: string, mode: Mode): string | null {
    return this.done.get(`${mode === "css" ? "t" : "b"}:${path}`) ?? null;
  }

  // Text composed from inlined parts: a nested part is counted once per level it passes, so past
  // this many levels of the srcdoc cap the page is surely over it.
  spend(n: number) {
    this.work += n;
    if (this.work > HTML_SRCDOC_MAX * (HTML_IMPORT_DEPTH + 1)) throw TOO_LARGE;
  }

  // Text put into the page, all of which the srcdoc holds.
  place(n: number) {
    this.placed += n;
    if (this.placed > HTML_SRCDOC_MAX) throw TOO_LARGE;
  }

  private outside(path: string): boolean {
    if (this.relative === null || path.startsWith("/")) return true;
    const full = join(dirOf(this.relative), path);
    return full === ".." || full.startsWith("../") || /^[^/]*:/.test(full);
  }

  private async slot() {
    if (this.active < HTML_READS_AT_ONCE) this.active++;
    else await new Promise<void>((r) => this.waiting.push(r));
  }

  // A freed slot passes straight to the next waiter, so a new caller cannot take it first.
  private free() {
    const next = this.waiting.shift();
    if (next) next();
    else this.active--;
  }

  // Caps are reserved in the order of the calls, whatever order the opens answer in.
  private async read(path: string, mode: Mode): Promise<string | null> {
    // The count only grows, so a file past the cap now is past it once the earlier reads settle.
    if (this.count >= HTML_FILES_MAX || this.probes >= probesMax()) return this.skip("large", path);
    this.probes++;
    const before = this.order;
    let reserved = () => {};
    const mine = new Promise<void>((r) => {
      reserved = r;
    });
    this.order = Promise.all([before, mine]).then(() => {});
    let probe: ViewerFile | undefined;
    await this.slot();
    try {
      try {
        probe = await viewerOpenRelative(this.root, path);
      } catch (e) {
        const refused = String(e).includes(REFUSED) && this.outside(path);
        this.skip(refused ? "outside" : "missing", path);
        return null;
      }
      if (!probe?.id) return this.skip("missing", path);
      await before;
      if (mode === "image" && probe.kind !== "image") return null;
      const cap = mode === "css" ? Math.min(HTML_CSS_MAX, HTML_FILE_MAX) : HTML_FILE_MAX;
      const size = probe.bytes ?? 0;
      if (this.count >= HTML_FILES_MAX || size > cap || this.total + size > HTML_FILES_TOTAL) {
        return this.skip("large", path);
      }
      this.count++;
      this.total += size;
      reserved();
      let value: string;
      let actual: number;
      if (mode === "css") {
        value = (await viewerText(probe.id)).text;
        actual = value.length;
      } else {
        const bytes = new Uint8Array(await viewerBytes(probe.id));
        const type =
          mode === "font" ? FONTS[ext(path)] : (probe.mediaType ?? "application/octet-stream");
        value = `data:${type};base64,${base64(bytes)}`;
        actual = bytes.byteLength;
      }
      const extra = actual - size;
      if (actual > cap || this.total + extra > HTML_FILES_TOTAL) return this.skip("large", path);
      this.total += extra;
      this.loaded.add(path);
      return value;
    } catch {
      return this.skip("missing", path);
    } finally {
      reserved();
      if (probe?.id) viewerClose(probe.id).catch(() => {});
      this.free();
    }
  }

  private skip(why: Skip, path: string): null {
    this.skipped[why].add(path);
    return null;
  }
}

// Stylesheets load first, every file once; then they are written out without waiting, in order.
class Sheets {
  private refs = new Map<string, CssRef[]>();
  private depths = new Map<string, number>();
  private written = new Map<string, string>();

  constructor(private files: Loader) {}

  refsOf(path: string, css: string): CssRef[] {
    let found = this.refs.get(path);
    if (!found) {
      found = cssRefs(css);
      this.refs.set(path, found);
    }
    return found;
  }

  /** Loads a linked or imported sheet at `depth` and what it names. */
  async open(path: string, depth: number): Promise<void> {
    const css = await this.files.load(path, "css");
    const at = this.depths.get(path);
    if (css === null || (at !== undefined && at <= depth)) return;
    this.depths.set(path, depth);
    await this.gather(this.refsOf(path, css), dirOf(path), depth);
  }

  /** Loads the images, fonts and imports that CSS names. */
  async gather(refs: CssRef[], dir: string, depth: number): Promise<void> {
    const jobs: Promise<unknown>[] = [];
    for (const r of refs) {
      const ref = target(r.value);
      if (ref === null) continue;
      const path = join(dir, ref);
      if (r.kind !== "import") jobs.push(this.files.load(path, modeOf(path)));
      else if (depth < HTML_IMPORT_DEPTH) jobs.push(this.open(path, depth + 1));
    }
    await Promise.all(jobs);
  }

  /** The CSS with what it names inlined; `seen` is the chain of sheets that led here. */
  write(css: string, refs: CssRef[], dir: string, depth: number, seen: string[]): string {
    let out = "";
    let at = 0;
    for (const r of refs) {
      const part = this.part(r, dir, depth, seen);
      if (part === null) continue;
      this.files.spend(part.length);
      out += css.slice(at, r.start) + part;
      at = r.end;
    }
    return out + css.slice(at);
  }

  private part(r: CssRef, dir: string, depth: number, seen: string[]): string | null {
    const ref = target(r.value);
    if (ref === null) return null;
    const path = join(dir, ref);
    if (r.kind !== "import") {
      const data = this.files.value(path, modeOf(path));
      if (data === null) return null;
      return r.kind === "url" ? `url(${data})` : `"${data}"`;
    }
    if (depth >= HTML_IMPORT_DEPTH || seen.includes(path)) return null;
    const css = this.files.value(path, "css");
    if (css === null) return null;
    // Each sheet is written once per depth, however often it is imported.
    const key = `${depth + 1}:${path}`;
    let text = this.written.get(key);
    if (text === undefined) {
      text = this.write(css, this.refsOf(path, css), dirOf(path), depth + 1, [...seen, path]);
      this.written.set(key, text);
    }
    return r.media === undefined ? text : `@media ${r.media} {\n${text}\n}`;
  }
}

/** The page with its stylesheets, images and fonts inlined, from an inert parse. */
export async function inlinePage(
  text: string,
  root: string,
  relative: string | null = null,
): Promise<Inlined> {
  const files = new Loader(root, relative);
  const sheets = new Sheets(files);
  const doc = new DOMParser().parseFromString(text, "text/html");
  for (const b of doc.querySelectorAll("base")) b.remove();
  const jobs: Promise<unknown>[] = [];
  const writes: (() => void)[] = [];
  const image = (el: Element, attr: string, at = 0, length?: number) => {
    const value = el.getAttribute(attr) ?? "";
    const end = length === undefined ? value.length : at + length;
    const ref = target(value.slice(at, end));
    if (ref === null) return;
    const path = join("", ref);
    jobs.push(files.load(path, "image"));
    writes.push(() => {
      const data = files.value(path, "image");
      if (data === null) return;
      const next = value.slice(0, at) + data + value.slice(end);
      files.place(next.length);
      el.setAttribute(attr, next);
    });
  };
  const srcset = (el: Element) => {
    const m = /^[\t\n\f\r ,]*([^\t\n\f\r ]*)/.exec(el.getAttribute("srcset") ?? "") ?? ["", ""];
    image(el, "srcset", m[0].length - m[1].length, m[1].replace(/,+$/, "").length);
  };
  const stylesheet = (el: Element) => {
    const ref = target(el.getAttribute("href") ?? "");
    if (ref === null) return;
    const path = join("", ref);
    jobs.push(sheets.open(path, 0));
    writes.push(() => {
      const css = files.value(path, "css");
      if (css === null) return;
      const out = escapeStyle(sheets.write(css, sheets.refsOf(path, css), dirOf(path), 0, [path]));
      files.place(out.length);
      const style = doc.createElement("style");
      const media = el.getAttribute("media");
      if (media) style.setAttribute("media", media);
      style.textContent = out;
      el.replaceWith(style);
    });
  };
  const rewrite = (css: string, imports: boolean, put: (css: string) => void) => {
    const refs = cssRefs(css, imports);
    jobs.push(sheets.gather(refs, "", 0));
    writes.push(() => {
      const out = sheets.write(css, refs, "", 0, []);
      if (out === css) return;
      files.place(out.length);
      put(out);
    });
  };
  const rules: [string, (el: Element) => void][] = [
    ["link[rel~=stylesheet i][href]:not([rel~=alternate i])", stylesheet],
    [
      "style",
      (el) => rewrite(el.textContent ?? "", true, (c) => (el.textContent = escapeStyle(c))),
    ],
    [
      "[style]",
      (el) => rewrite(el.getAttribute("style") ?? "", false, (c) => el.setAttribute("style", c)),
    ],
    ["img[src], input[type=image i][src]", (el) => image(el, "src")],
    ["img[srcset], picture source[srcset]", srcset],
    ["video[poster]", (el) => image(el, "poster")],
    ["image[href]", (el) => image(el, "href")],
    ["image", (el) => el.hasAttribute("xlink:href") && image(el, "xlink:href")],
  ];
  for (const el of doc.querySelectorAll(rules.map(([s]) => s).join(","))) {
    for (const [s, run] of rules) if (el.matches(s)) run(el);
  }
  await Promise.all(jobs);
  const list = (why: Skip) => [...files.skipped[why]];
  const counts = {
    loaded: files.loaded.size,
    skipped: { outside: list("outside"), large: list("large"), missing: list("missing") },
  };
  if (files.loaded.size === 0) return { html: null, ...counts, tooLarge: false };
  try {
    for (const write of writes) write();
  } catch (e) {
    if (e !== TOO_LARGE) throw e;
    return { html: null, ...counts, tooLarge: true };
  }
  const doctype = doc.doctype ? new XMLSerializer().serializeToString(doc.doctype) : "";
  const html = doctype + doc.documentElement.outerHTML;
  const tooLarge = withCsp(html).length > HTML_SRCDOC_MAX;
  return { html: tooLarge ? null : html, ...counts, tooLarge };
}
