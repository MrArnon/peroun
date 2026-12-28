export type Declaration = [property: string, value: string];
export type CssRule = { selectors: string[]; declarations: Declaration[]; media: string | null };

function splitTop(text: string, sep: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let quote = "";
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (quote) {
      if (ch === quote) quote = "";
    } else if (ch === '"' || ch === "'") quote = ch;
    else if (ch === "(" || ch === "[") depth++;
    else if (ch === ")" || ch === "]") depth--;
    else if (ch === sep && depth === 0) {
      parts.push(text.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map((p) => p.trim()).filter(Boolean);
}

function declarations(body: string): Declaration[] {
  return splitTop(body, ";").flatMap((d): Declaration[] => {
    const at = d.indexOf(":");
    if (at < 0) return [];
    const value = d
      .slice(at + 1)
      .replace(/!important\s*$/, "")
      .replace(/\s+/g, " ")
      .trim();
    return [[d.slice(0, at).trim().toLowerCase(), value]];
  });
}

// Style rules in source order; rules inside at-rule blocks are flattened in place, with their media.
export function parseCss(source: string): CssRule[] {
  const css = source.replace(/\/\*[\s\S]*?\*\//g, "");
  const rules: CssRule[] = [];
  const walk = (from: number, to: number, media: string | null) => {
    let prelude = from;
    let i = from;
    while (i < to) {
      const ch = css[i];
      if (ch === ";") {
        prelude = i + 1;
      } else if (ch === "{") {
        let depth = 1;
        let j = i + 1;
        while (j < to && depth > 0) {
          if (css[j] === "{") depth++;
          else if (css[j] === "}") depth--;
          j++;
        }
        const head = css.slice(prelude, i).trim();
        if (head.startsWith("@")) {
          if (!/^@(font-face|keyframes|-webkit-keyframes|property|page)\b/.test(head)) {
            walk(i + 1, j - 1, head.startsWith("@media") ? head : media);
          }
        } else {
          rules.push({
            media,
            selectors: splitTop(head, ","),
            declarations: declarations(css.slice(i + 1, j - 1)),
          });
        }
        i = j;
        prelude = j;
        continue;
      }
      i++;
    }
  };
  walk(0, css.length, null);
  return rules;
}

export type State = "rest" | "hover" | "focus";

const STATE_ATTR: Record<Exclude<State, "rest">, string> = {
  hover: "data-test-hover",
  focus: "data-test-focus-visible",
};

function stateSelector(selector: string): string {
  return selector
    .replace(/:hover\b/g, `[${STATE_ATTR.hover}]`)
    .replace(/:focus-visible\b/g, `[${STATE_ATTR.focus}]`);
}

function matches(el: Element, selector: string): boolean {
  if (selector.includes("::") || /:(before|after|placeholder)\b/.test(selector)) return false;
  try {
    return el.matches(stateSelector(selector));
  } catch {
    return false;
  }
}

// Declarations, in order, from the rules outside media blocks that match the element in a state.
export function matched(rules: CssRule[], el: Element, state: State = "rest"): Declaration[] {
  for (const attr of Object.values(STATE_ATTR)) el.removeAttribute(attr);
  if (state !== "rest") el.setAttribute(STATE_ATTR[state], "");
  const out = rules
    .filter((r) => !r.media && r.selectors.some((s) => matches(el, s)))
    .flatMap((r) => r.declarations);
  if (state !== "rest") el.removeAttribute(STATE_ATTR[state]);
  return out;
}

export function last(decls: Declaration[], properties: string[]): string | undefined {
  for (let i = decls.length - 1; i >= 0; i--) {
    if (properties.includes(decls[i][0])) return decls[i][1];
  }
  return undefined;
}

// Specificity is zero when nothing is left once every :where(...) group is removed.
export function zeroSpecificity(selector: string): boolean {
  let rest = selector;
  for (;;) {
    const at = rest.indexOf(":where(");
    if (at < 0) break;
    let depth = 0;
    let end = at + ":where".length;
    for (; end < rest.length; end++) {
      if (rest[end] === "(") depth++;
      else if (rest[end] === ")" && --depth === 0) break;
    }
    rest = rest.slice(0, at) + rest.slice(end + 1);
  }
  return rest.replace(/[\s>+~*]/g, "") === "";
}
