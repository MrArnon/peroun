export type CssRef = {
  start: number;
  end: number;
  value: string;
  kind: "import" | "url" | "string";
};
type Tok = { t: string; v: string; s: number; e: number };

const WS = " \t\n\r\f";
const NL = "\n\r\f";
const space = (c: string | undefined) => c !== undefined && WS.includes(c);
const newline = (c: string | undefined) => c !== undefined && NL.includes(c);
const isStart = (c: string | undefined) => c !== undefined && (/[a-zA-Z_]/.test(c) || c > "\x7f");
const isName = (c: string | undefined) => c !== undefined && (/[\w-]/.test(c) || c > "\x7f");
const validEscape = (s: string, i: number) => s[i] === "\\" && !newline(s[i + 1]);

// i is just past the backslash.
function decodeEscape(s: string, i: number): [string, number] {
  let j = i;
  while (j - i < 6 && /[0-9a-fA-F]/.test(s[j] ?? "")) j++;
  if (j > i) {
    const n = Number.parseInt(s.slice(i, j), 16);
    if (space(s[j])) j += s[j] === "\r" && s[j + 1] === "\n" ? 2 : 1;
    const bad = n === 0 || n > 0x10ffff || (n >= 0xd800 && n <= 0xdfff);
    return [bad ? "\uFFFD" : String.fromCodePoint(n), j];
  }
  if (j >= s.length) return ["\uFFFD", j];
  const ch = String.fromCodePoint(s.codePointAt(j) ?? 0xfffd);
  return [ch, j + ch.length];
}

function name(s: string, i: number): [string, number] {
  let out = "";
  for (;;) {
    if (isName(s[i])) out += s[i++];
    else if (validEscape(s, i)) {
      const [ch, j] = decodeEscape(s, i + 1);
      out += ch;
      i = j;
    } else return [out, i];
  }
}

function identStart(s: string, i: number): boolean {
  if (s[i] === "-") return isStart(s[i + 1]) || s[i + 1] === "-" || validEscape(s, i + 1);
  return isStart(s[i]) || validEscape(s, i);
}

function str(s: string, i: number): [string, number, boolean] {
  const q = s[i++];
  let out = "";
  while (i < s.length) {
    const c = s[i];
    if (c === q) return [out, i + 1, true];
    if (newline(c)) return [out, i, false];
    if (c === "\\") {
      if (newline(s[i + 1])) i += s[i + 1] === "\r" && s[i + 2] === "\n" ? 3 : 2;
      else if (i + 1 >= s.length) i++;
      else {
        const [ch, j] = decodeEscape(s, i + 1);
        out += ch;
        i = j;
      }
      continue;
    }
    out += c;
    i++;
  }
  return [out, i, true];
}

function badUrl(s: string, i: number): number {
  while (i < s.length) {
    if (s[i] === ")") return i + 1;
    i = validEscape(s, i) ? decodeEscape(s, i + 1)[1] : i + 1;
  }
  return i;
}

// i is just past "url(".
function url(s: string, i: number): [string | null, number] {
  while (space(s[i])) i++;
  let out = "";
  while (i < s.length) {
    const c = s[i];
    if (c === ")") return [out, i + 1];
    if (space(c)) {
      while (space(s[i])) i++;
      if (i >= s.length) return [out, i];
      return s[i] === ")" ? [out, i + 1] : [null, badUrl(s, i)];
    }
    if (c === '"' || c === "'" || c === "(" || c <= "\x1f" || c === "\x7f")
      return [null, badUrl(s, i)];
    if (c === "\\") {
      if (!validEscape(s, i)) return [null, badUrl(s, i)];
      const [ch, j] = decodeEscape(s, i + 1);
      out += ch;
      i = j;
      continue;
    }
    out += c;
    i++;
  }
  return [out, i];
}

const NUMBER = /[+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?/y;

// The tokens of CSS Syntax 3 that matter here; whitespace and comments are dropped.
function tokens(s: string): Tok[] {
  const out: Tok[] = [];
  let i = 0;
  while (i < s.length) {
    const start = i;
    const c = s[i];
    let t = c;
    let v = "";
    NUMBER.lastIndex = i;
    if (s.startsWith("/*", i)) {
      const e = s.indexOf("*/", i + 2);
      i = e < 0 ? s.length : e + 2;
      continue;
    }
    if (space(c)) {
      while (space(s[i])) i++;
      continue;
    }
    if (c === '"' || c === "'") {
      const [x, j, ok] = str(s, i);
      [t, v, i] = [ok ? "s" : "bad", x, j];
    } else if (NUMBER.test(s)) {
      i = NUMBER.lastIndex;
      if (identStart(s, i)) i = name(s, i)[1];
      else if (s[i] === "%") i++;
      t = "n";
    } else if ((c === "@" || c === "#") && (isName(s[i + 1]) || validEscape(s, i + 1))) {
      [v, i] = name(s, i + 1);
      v = v.toLowerCase();
    } else if (identStart(s, i)) {
      [v, i] = name(s, i);
      v = v.toLowerCase();
      t = "i";
      if (s[i] === "(") {
        i++;
        t = "f";
        let j = i;
        while (space(s[j])) j++;
        if (v === "url" && s[j] !== '"' && s[j] !== "'") {
          const [u, k] = url(s, i);
          [t, v, i] = [u === null ? "bad" : "u", u ?? "", k];
        }
      }
    } else i += c.length;
    out.push({ t, v, s: start, e: i });
  }
  return out;
}

const IMAGE_SETS = ["image-set", "-webkit-image-set"];

/** References in CSS: url(), the strings of image-set(), and @import before any block. */
export function cssRefs(css: string, imports = true): CssRef[] {
  const ts = tokens(css);
  const refs: CssRef[] = [];
  const stack: { name: string; s: number; v?: string }[] = [];
  let blocks = 0;
  for (let k = 0; k < ts.length; k++) {
    const t = ts[k];
    const top = stack.at(-1);
    if (top?.name === "url" && t.t !== ")" && !(t.t === "s" && top.v === undefined)) top.name = "";
    if (t.t === "{") blocks++;
    if (t.t === "@" && t.v === "import" && imports && blocks === 0 && stack.length === 0) {
      let m = k + 1;
      let value: string | undefined;
      const n = ts[m];
      if (n?.t === "s" || n?.t === "u") value = n.v;
      else if (n?.t === "f" && n.v === "url" && ts[m + 1]?.t === "s" && ts[m + 2]?.t === ")") {
        value = ts[m + 1].v;
        m += 2;
      }
      if (value !== undefined) {
        while (m < ts.length && ts[m].t !== ";") m++;
        refs.push({ start: t.s, end: m < ts.length ? ts[m].e : css.length, value, kind: "import" });
        k = m;
        continue;
      }
    }
    if (t.t === "f" || t.t === "(") stack.push({ name: t.t === "f" ? t.v : "", s: t.s });
    else if (t.t === ")") {
      const f = stack.pop();
      if (f?.name === "url" && f.v !== undefined) {
        refs.push({ start: f.s, end: t.e, value: f.v, kind: "url" });
      }
    } else if (t.t === "u") refs.push({ start: t.s, end: t.e, value: t.v, kind: "url" });
    else if (t.t === "s" && top?.name === "url") top.v = t.v;
    else if (t.t === "s" && top && IMAGE_SETS.includes(top.name)) {
      refs.push({ start: t.s, end: t.e, value: t.v, kind: "string" });
    }
  }
  return refs;
}
