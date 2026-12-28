import type { Extension, StateEffectType } from "@codemirror/state";
import type { DecorationSet, ViewUpdate } from "@codemirror/view";
import { languageFor } from "../viewer/tokens/languages";
import { COMMENT_MARKS } from "./comments";
import { findPanel } from "./findPanel";
import { guessIndent } from "./indent";
import { visibleMarks } from "./marks";
import { type OverlayKit, overlayKit } from "./overlay";
import { editorTheme, reducedMotion } from "./theme";
import { tokensPlugin } from "./tokens";

export type Lib = typeof import("./library");

export type SetupOptions = {
  name: string;
  text: string;
  hint: string | null;
  bytes: number;
  platform: "mac" | "other";
  readOnly: boolean;
  wrap: boolean;
  language: Extension;
  onUpdate: (update: ViewUpdate) => void;
  onLarge: (large: boolean) => void;
  onWrapKey: () => void;
  onStep: (direction: 1 | -1) => boolean;
};

export type Setup = {
  extensions: (opts: SetupOptions) => Extension[];
  wrap: (on: boolean) => Extension;
  readOnly: (on: boolean) => Extension;
  // The position whose line is marked as the link's target, or null.
  target: StateEffectType<number | null>;
  overlay: OverlayKit;
  compartments: {
    wrap: InstanceType<Lib["Compartment"]>;
    readOnly: InstanceType<Lib["Compartment"]>;
    language: InstanceType<Lib["Compartment"]>;
  };
};

export function buildSetup(lib: Lib): Setup {
  const { Decoration, EditorState, EditorView } = lib;
  const overlay = overlayKit(lib);
  const wrapPart = new lib.Compartment();
  const readOnlyPart = new lib.Compartment();
  const languagePart = new lib.Compartment();
  const target = lib.StateEffect.define<number | null>();
  const targetLine = Decoration.line({ class: "line-target" });
  const targetField = lib.StateField.define<DecorationSet>({
    create: () => Decoration.none,
    update(set, tr) {
      let next = set.map(tr.changes);
      for (const e of tr.effects) {
        if (!e.is(target)) continue;
        next =
          e.value == null
            ? Decoration.none
            : Decoration.set([targetLine.range(tr.state.doc.lineAt(e.value).from)]);
      }
      return next;
    },
    provide: (f) => EditorView.decorations.from(f),
  });
  const wrap = (on: boolean): Extension => (on ? EditorView.lineWrapping : []);
  const readOnly = (on: boolean): Extension => [
    EditorState.readOnly.of(on),
    EditorView.editable.of(!on),
  ];

  function extensions(opts: SetupOptions): Extension[] {
    const end = opts.text.indexOf("\n");
    const language = languageFor(opts.hint, end < 0 ? opts.text : opts.text.slice(0, end));
    const marks = language ? COMMENT_MARKS[language] : undefined;
    return [
      lib.lineNumbers(),
      overlay.extension,
      lib.highlightActiveLineGutter(),
      lib.highlightActiveLine(),
      lib.drawSelection({ cursorBlinkRate: reducedMotion() ? 0 : 1200 }),
      EditorState.allowMultipleSelections.of(true),
      EditorView.clickAddsSelectionRange.of((e) => e.altKey),
      lib.rectangularSelection({ eventFilter: (e) => e.altKey && e.shiftKey }),
      lib.history(),
      lib.closeBrackets(),
      lib.bracketMatching(),
      lib.search({
        top: true,
        createPanel: (view) => findPanel(lib, { editable: () => !view.state.readOnly })(view),
      }),
      visibleMarks(lib),
      lib.indentUnit.of(guessIndent(opts.text)),
      EditorState.tabSize.of(4),
      wrapPart.of(wrap(opts.wrap)),
      readOnlyPart.of(readOnly(opts.readOnly)),
      EditorView.contentAttributes.of({ "aria-label": `${opts.name} editor` }),
      marks?.line || marks?.block
        ? EditorState.languageData.of(() => [{ commentTokens: marks }])
        : [],
      lib.altGraphWatch,
      lib.keymap.of([
        { key: "F7", run: () => opts.onStep(1), shift: () => opts.onStep(-1) },
        ...lib.editorKeymap(opts.platform),
      ]),
      EditorView.domEventHandlers({
        keydown: (e) => {
          const plain = e.altKey && !e.ctrlKey && !e.metaKey && !e.getModifierState?.("AltGraph");
          if (!plain) return false;
          // On macOS Option keys type text, so only an Option+Z that types nothing else counts.
          const ascii = /^[!-~]$/.test(e.key);
          const z =
            ascii || opts.platform === "mac" ? e.key.toLowerCase() === "z" : e.code === "KeyZ";
          if (!z) return false;
          opts.onWrapKey();
          return true;
        },
      }),
      tokensPlugin(lib, { hint: opts.hint, bytes: opts.bytes, onLarge: opts.onLarge }),
      targetField,
      editorTheme(lib),
      EditorView.updateListener.of(opts.onUpdate),
      languagePart.of(opts.language),
    ];
  }

  return {
    extensions,
    wrap,
    readOnly,
    target,
    overlay,
    compartments: { wrap: wrapPart, readOnly: readOnlyPart, language: languagePart },
  };
}
