const LIMIT = 8_000;

type Out = { t: string; p: string };

const esc = (s: string) => s.replace(/[{}]/g, "\\$&");

// The protocol's snippet syntax as the library's template; nested fields keep their text only.
export function toTemplate(snippet: string): { template: string; plain: string } {
  const s = snippet;
  let i = 0;
  let bad = s.length > LIMIT;

  const run = (inside: boolean): Out => {
    let t = "";
    let p = "";
    while (i < s.length) {
      const c = s[i];
      if (c === "\\" && /[$}\\]/.test(s[i + 1] ?? "")) {
        t += esc(s[i + 1]);
        p += s[i + 1];
        i += 2;
        continue;
      }
      if (inside && c === "}") return { t, p };
      const m = c === "$" ? marker() : null;
      if (m) {
        t += m.t;
        p += m.p;
        continue;
      }
      t += esc(c);
      p += c;
      i++;
    }
    if (inside) bad = true;
    return { t, p };
  };

  const marker = (): Out | null => {
    const rest = s.slice(i);
    let m = /^\$(\d+)/.exec(rest);
    if (m) {
      i += m[0].length;
      return { t: `\${${m[1]}}`, p: "" };
    }
    m = /^\$[A-Za-z_]\w*/.exec(rest);
    if (m) {
      i += m[0].length;
      return { t: "", p: "" };
    }
    m = /^\$\{(\d+|[A-Za-z_]\w*)/.exec(rest);
    if (!m) return null;
    i += m[0].length;
    const tab = /^\d/.test(m[1]);
    let inner: Out = { t: "", p: "" };
    if (s[i] === ":") {
      i++;
      inner = run(true);
    } else if (tab && s[i] === "|") {
      const end = s.indexOf("|}", i);
      if (end < 0) {
        bad = true;
        i = s.length;
        return inner;
      }
      const first = s.slice(i + 1, end).split(",")[0];
      inner = { t: esc(first), p: first };
      i = end + 1;
    }
    if (s[i] !== "}") {
      bad = true;
      return inner;
    }
    i++;
    if (!tab) return { t: esc(inner.p), p: inner.p };
    if (/[{}\r\n]/.test(inner.p)) bad = true;
    return { t: `\${${m[1]}${inner.p ? `:${inner.p}` : ""}}`, p: inner.p };
  };

  const out = run(false);
  return bad ? { template: esc(out.p), plain: out.p } : { template: out.t, plain: out.p };
}
