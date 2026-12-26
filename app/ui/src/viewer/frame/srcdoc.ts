export const FRAME_CSP =
  "default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:";

const META = `<meta http-equiv="Content-Security-Policy" content="${FRAME_CSP}">`;

const tag = (name: string) => new RegExp(String.raw`<${name}(?=[\s/>])[^>]*>`, "yi");
const DOCTYPE = tag("!doctype");
const HTML = tag("html");
const HEAD = tag("head");
const SPACE = /\s+/y;

function at(re: RegExp, html: string, pos: number): number {
  re.lastIndex = pos;
  return re.test(html) ? re.lastIndex : -1;
}

// The meta must be the first element the parser sees, or earlier elements could load first.
// A linear scan: nested regex quantifiers over leading whitespace backtrack exponentially.
function insertAt(html: string): number {
  let pos = 0;
  let doctypeEnd = -1;
  let sawHtml = false;
  for (;;) {
    const spaced = at(SPACE, html, pos);
    if (spaced >= 0) pos = spaced;
    if (html.startsWith("<!--", pos)) {
      const close = html.indexOf("-->", pos + 4);
      if (close < 0) break;
      pos = close + 3;
      continue;
    }
    const head = at(HEAD, html, pos);
    if (head >= 0) return head;
    const doctype = at(DOCTYPE, html, pos);
    if (doctype >= 0) {
      if (doctypeEnd < 0 && !sawHtml) doctypeEnd = doctype;
      pos = doctype;
      continue;
    }
    const htmlTag = at(HTML, html, pos);
    if (htmlTag < 0) break;
    sawHtml = true;
    pos = htmlTag;
  }
  return Math.max(doctypeEnd, 0);
}

export function withCsp(html: string): string {
  const pos = insertAt(html);
  return html.slice(0, pos) + META + html.slice(pos);
}
