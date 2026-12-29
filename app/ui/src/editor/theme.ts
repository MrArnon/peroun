import type { Extension } from "@codemirror/state";
import type { Lib } from "./setup";

export const reducedMotion = (): boolean => {
  try {
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  } catch {
    return false;
  }
};

// Line backgrounds (the current line, git's marks) cover the drawn selection.
function selectedText(lib: Lib): Extension {
  const mark = lib.Decoration.mark({ class: "cm-selectedText" });
  return lib.EditorView.decorations.compute(["selection"], (state) =>
    lib.Decoration.set(
      state.selection.ranges.filter((r) => !r.empty).map((r) => mark.range(r.from, r.to)),
    ),
  );
}

// The library's theme from the app's tokens, so light and dark follow the app.
export function editorTheme(lib: Lib): Extension {
  const theme = lib.EditorView.theme({
    "&": { color: "var(--fg)", backgroundColor: "var(--bg)", height: "100%" },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "1.5" },
    ".cm-content": { caretColor: "var(--editor-cursor)" },
    ".cm-cursor, .cm-dropCursor": {
      borderLeftColor: "var(--editor-cursor)",
      borderLeftWidth: "2px",
    },
    "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection":
      { backgroundColor: "var(--editor-selection)" },
    ".cm-selectedText": { backgroundColor: "var(--editor-selection)" },
    ".cm-activeLine": { backgroundColor: "var(--editor-active-line)" },
    ".cm-gutters": {
      backgroundColor: "var(--bg)",
      color: "var(--muted-fg)",
      borderRight: "1px solid var(--border)",
    },
    ".cm-activeLineGutter": { backgroundColor: "var(--editor-active-line)", color: "var(--fg)" },
    // The match's colours reach the highlighted words and the selection drawn inside it.
    ".cm-searchMatch, .cm-searchMatch *": {
      backgroundColor: "var(--warn-bg)",
      color: "var(--warn-fg)",
    },
    ".cm-searchMatch-selected, .cm-searchMatch-selected *": {
      backgroundColor: "var(--accent-bg)",
      color: "var(--accent-fg)",
    },
    ".cm-searchMatch-selected": { outline: "2px solid var(--fg)" },
    "&.cm-focused .cm-matchingBracket": {
      outline: "1px solid var(--accent)",
      backgroundColor: "transparent",
    },
    "&.cm-focused .cm-nonmatchingBracket": {
      outline: "1px solid var(--danger-fg)",
      backgroundColor: "transparent",
    },
    ".cm-panels": { backgroundColor: "var(--surface-bg)", color: "var(--surface-fg)" },
    ".cm-panels.cm-panels-top": { borderBottom: "1px solid var(--border)" },
    ".cm-panel input, .cm-panel button": { font: "inherit", fontSize: "var(--text-small)" },
    ".cm-button": {
      backgroundImage: "none",
      backgroundColor: "var(--surface-1-bg)",
      color: "var(--surface-1-fg)",
      border: "1px solid var(--border-strong)",
      borderRadius: "var(--radius-control)",
    },
    ".cm-button:active": { backgroundImage: "none" },
    ".cm-textfield": {
      border: "1px solid var(--border-strong)",
      backgroundColor: "var(--bg)",
      color: "var(--fg)",
    },
    ".cm-tooltip": {
      border: "1px solid var(--border-strong)",
      borderRadius: "var(--radius-control)",
      backgroundColor: "var(--surface-bg)",
      color: "var(--surface-fg)",
    },
    ".cm-tooltip-autocomplete ul li[aria-selected]": {
      backgroundColor: "var(--accent-bg)",
      color: "var(--accent-fg)",
    },
  });
  return [theme, selectedText(lib)];
}
