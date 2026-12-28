import type { SearchQuery } from "@codemirror/search";
import type { EditorState } from "@codemirror/state";
import type { EditorView, Panel, ViewUpdate } from "@codemirror/view";
import { Icon, type IconName } from "../ui/icons";
import type { Lib } from "./setup";

export type MatchCount = { current: number | null; total: number; capped: boolean };

export function matchCount(state: EditorState, query: SearchQuery, cap = 1_000): MatchCount {
  if (!query.valid) return { current: null, total: 0, capped: false };
  const { from, to } = state.selection.main;
  const cursor = query.getCursor(state);
  let current: number | null = null;
  let total = 0;
  for (let next = cursor.next(); !next.done; next = cursor.next()) {
    if (total === cap) return { current, total, capped: true };
    total++;
    if (next.value.from === from && next.value.to === to) current = total;
  }
  return { current, total, capped: false };
}

const number = (n: number) => n.toLocaleString("en-US");

function countText(query: SearchQuery, count: MatchCount): string {
  if (!query.search) return "";
  if (count.total === 0) return "No matches";
  const total = `${number(count.total)}${count.capped ? "+" : ""}`;
  if (count.current !== null) return `${number(count.current)} of ${total}`;
  return count.total === 1 && !count.capped ? "1 match" : `${total} matches`;
}

const SVG = "http://www.w3.org/2000/svg";

// The app's icon element tree, written out as DOM for a panel the editor library owns.
function svgFrom(node: unknown, into: Element) {
  if (Array.isArray(node)) {
    for (const child of node) svgFrom(child, into);
    return;
  }
  if (typeof node === "string") into.append(node);
  if (!node || typeof node !== "object" || !("props" in node)) return;
  const { type, props } = node as { type: unknown; props: Record<string, unknown> };
  if (typeof type !== "string") {
    svgFrom(props.children, into);
    return;
  }
  const el = document.createElementNS(SVG, type);
  for (const [name, value] of Object.entries(props)) {
    if (name === "children" || value == null || value === false) continue;
    const attr = name === "viewBox" ? name : name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
    el.setAttribute(attr, String(value));
  }
  svgFrom(props.children, el);
  into.append(el);
}

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  attrs: Record<string, string> = {},
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  node.className = className;
  for (const [name, value] of Object.entries(attrs)) node.setAttribute(name, value);
  return node;
}

function button(label: string, className: string, onClick: () => void, text?: string) {
  const b = el("button", `find-button ${className}`, { type: "button" });
  if (text !== undefined) b.textContent = text;
  if (text !== label) {
    b.setAttribute("aria-label", label);
    b.title = label;
  }
  b.addEventListener("click", onClick);
  return b;
}

function iconButton(label: string, className: string, icon: IconName, onClick: () => void) {
  const b = button(label, `find-icon ${className}`, onClick);
  svgFrom(Icon({ name: icon }), b);
  return b;
}

type Flag = "caseSensitive" | "wholeWord" | "regexp";

const TOGGLES: readonly [Flag, string, string][] = [
  ["caseSensitive", "Match case", "Aa"],
  ["wholeWord", "Whole word", "ab"],
  ["regexp", "Regular expression", ".*"],
];

export function findPanel(
  lib: Lib,
  opts: { editable: () => boolean },
): (view: EditorView) => Panel {
  return (view) => {
    let query = lib.getSearchQuery(view.state);
    let frame = 0;
    const field = (label: string, name: string, value: string) => {
      const input = el("input", "find-field", {
        "aria-label": label,
        placeholder: label,
        name,
        form: "",
        autocomplete: "off",
        spellcheck: "false",
      });
      input.value = value;
      input.addEventListener("input", commit);
      input.addEventListener("change", commit);
      return input;
    };
    const find = field("Find", "search", query.search);
    find.setAttribute("main-field", "true");
    const replace = field("Replace", "replace", query.replace);
    const toggles = new Map<Flag, HTMLButtonElement>();
    for (const [flag, label, glyph] of TOGGLES) {
      const t = button(
        label,
        "find-toggle",
        () => {
          t.setAttribute("aria-pressed", String(t.getAttribute("aria-pressed") !== "true"));
          commit();
        },
        glyph,
      );
      toggles.set(flag, t);
    }
    const status = el("span", "find-count", { role: "status" });
    const run = (command: (v: EditorView) => boolean) => () => {
      command(view);
    };
    const findRow = el("div", "find-row");
    findRow.append(
      find,
      ...toggles.values(),
      status,
      iconButton("Previous match", "find-previous", "chevron-down", run(lib.findPrevious)),
      iconButton("Next match", "find-next", "chevron-down", run(lib.findNext)),
      button("Select all matches", "find-text", run(lib.selectMatches), "All"),
      iconButton("Close", "find-close", "close", run(lib.closeSearchPanel)),
    );
    const replaceAll = button("Replace all", "find-text", run(lib.replaceAll), "Replace all");
    replaceAll.name = "replaceAll";
    const replaceRow = el("div", "find-row");
    replaceRow.append(
      replace,
      button("Replace", "find-text", run(lib.replaceNext), "Replace"),
      replaceAll,
    );
    const rows = el("div", "cm-search find-rows");
    rows.append(findRow);
    const dom = el("div", "find-bar");
    dom.append(rows);

    function commit() {
      const pressed = (flag: Flag) => toggles.get(flag)?.getAttribute("aria-pressed") === "true";
      const next = new lib.SearchQuery({
        search: find.value,
        replace: replace.value,
        literal: query.literal,
        caseSensitive: pressed("caseSensitive"),
        wholeWord: pressed("wholeWord"),
        regexp: pressed("regexp"),
      });
      if (next.eq(query)) return;
      query = next;
      view.dispatch({ effects: lib.setSearchQuery.of(next) });
    }

    function show(q: SearchQuery) {
      query = q;
      if (find.value !== q.search) find.value = q.search;
      if (replace.value !== q.replace) replace.value = q.replace;
      for (const [flag, t] of toggles) t.setAttribute("aria-pressed", String(q[flag]));
    }

    function editRow() {
      const on = opts.editable();
      if (on && !replaceRow.isConnected) rows.append(replaceRow);
      else if (!on && replaceRow.isConnected) replaceRow.remove();
    }

    function recount() {
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        const q = lib.getSearchQuery(view.state);
        status.textContent = countText(q, matchCount(view.state, q));
      });
    }

    dom.addEventListener("keydown", (e) => {
      if (lib.runScopeHandlers(view, e, "search-panel")) {
        e.preventDefault();
      } else if (e.key === "Enter" && e.target === find) {
        e.preventDefault();
        (e.shiftKey ? lib.findPrevious : lib.findNext)(view);
      } else if (e.key === "Enter" && e.target === replace) {
        e.preventDefault();
        lib.replaceNext(view);
      }
    });

    show(query);
    editRow();
    recount();

    return {
      dom,
      top: true,
      mount() {
        find.focus();
        find.select();
      },
      update(u: ViewUpdate) {
        const q = lib.getSearchQuery(u.state);
        if (!q.eq(query)) show(q);
        editRow();
        if (u.docChanged || u.selectionSet || q !== lib.getSearchQuery(u.startState)) recount();
      },
      destroy() {
        cancelAnimationFrame(frame);
      },
    };
  };
}
