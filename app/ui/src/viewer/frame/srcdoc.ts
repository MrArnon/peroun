export const FRAME_CSP =
  "default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:";

const META = `<meta http-equiv="Content-Security-Policy" content="${FRAME_CSP}">`;

// HTML whitespace only: the parser reads U+00A0, U+FEFF and the like as text or tag-name characters.
const WS = "\t\n\f\r ";
const SPACE = /[\t\n\f\r ]+/y;
const tagName = (name: string) => new RegExp(String.raw`<${name}(?=[\t\n\f\r />])`, "yi");
const HTML = tagName("html");
const HEAD = tagName("head");
const DOCTYPE = /<!doctype/iy;

function at(re: RegExp, html: string, pos: number): number {
  re.lastIndex = pos;
  return re.test(html) ? re.lastIndex : -1;
}

// Finds needles from rising offsets in linear total time: a match past the offset is reused.
function finder(html: string, needle: string): (from: number) => number {
  let found = -2;
  return (from) => {
    if (found === -1 || found >= from) return found;
    found = html.indexOf(needle, from);
    return found;
  };
}

// End of a comment opened at pos, as the tokenizer ends it: "<!-->" and "<!--->" are complete,
// else the first "-->" or "--!>".
function commentEnd(dashes: number, bang: number): number {
  if (dashes < 0) return bang < 0 ? -1 : bang + 4;
  if (bang < 0 || dashes < bang) return dashes + 3;
  return bang + 4;
}

// End of a start tag whose name ends at pos: the first ">" outside a quoted attribute value.
function tagEnd(html: string, pos: number): number {
  let state: "between" | "name" | "beforeValue" | "unquoted" = "between";
  for (let i = pos; i < html.length; i++) {
    const c = html[i];
    const space = WS.includes(c);
    if (state === "beforeValue") {
      if (c === '"' || c === "'") {
        const close = html.indexOf(c, i + 1);
        if (close < 0) return -1;
        i = close;
        state = "between";
      } else if (c === ">") return i + 1;
      else if (!space) state = "unquoted";
      continue;
    }
    if (c === ">") return i + 1;
    if (state === "unquoted") {
      if (space) state = "between";
    } else if (c === "/") state = "between";
    else if (c === "=" && state === "name") state = "beforeValue";
    else if (!space) state = "name";
  }
  return -1;
}

// The meta must be the first element the parser sees, or earlier elements could load first.
// Tokens are matched as the HTML tokenizer ends them; anything else stops the scan, and the
// meta then goes after a leading doctype or at the start, which is always safe.
function insertAt(html: string): number {
  let pos = 0;
  let doctypeEnd = -1;
  let sawHtml = false;
  const dashes = finder(html, "-->");
  const bang = finder(html, "--!>");
  for (;;) {
    const spaced = at(SPACE, html, pos);
    if (spaced >= 0) pos = spaced;
    let next = -1;
    if (html.startsWith("<!--", pos)) {
      next = commentEnd(dashes(pos + 2), bang(pos + 4));
    } else if (at(DOCTYPE, html, pos) >= 0) {
      const close = html.indexOf(">", pos + 9);
      next = close < 0 ? -1 : close + 1;
      if (next >= 0 && doctypeEnd < 0 && !sawHtml) doctypeEnd = next;
    } else {
      const head = at(HEAD, html, pos);
      if (head >= 0) {
        const end = tagEnd(html, head);
        if (end >= 0) return end;
        break;
      }
      const htmlTag = at(HTML, html, pos);
      if (htmlTag >= 0) {
        next = tagEnd(html, htmlTag);
        sawHtml = true;
      }
    }
    if (next < 0) break;
    pos = next;
  }
  return Math.max(doctypeEnd, 0);
}

export function withCsp(html: string): string {
  const pos = insertAt(html);
  return html.slice(0, pos) + META + html.slice(pos);
}
