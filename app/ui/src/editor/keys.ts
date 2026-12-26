import { closeBracketsKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, historyKeymap, indentWithTab } from "@codemirror/commands";
import { gotoLine, searchKeymap } from "@codemirror/search";
import { type Command, EditorView, type KeyBinding } from "@codemirror/view";

// The library's key names the editor gives up, so the app's own handler gets the key.
export const APP_KEYS: readonly string[] = ["Mod-l", "Mod-i", "Mod-Alt-g"];

// Per system: Mod-g is go to line's Ctrl+G off macOS; on macOS these Option keys type text.
const DROPPED = {
  mac: ["Shift-Alt-m", "Alt-i", "Alt-`"],
  other: ["Mod-g"],
} as const;

let altGraph = false;

// Records AltGr before the key maps run, so AltGr text is typed.
export const altGraphWatch = EditorView.domEventObservers({
  keydown: (event) => {
    altGraph = event.getModifierState?.("AltGraph") ?? false;
  },
});

const guard =
  (run: Command): Command =>
  (view) =>
    !altGraph && run(view);

function nameOn(binding: KeyBinding, platform: "mac" | "other"): string | undefined {
  return platform === "mac"
    ? (binding.mac ?? binding.key)
    : (binding.key ?? binding.win ?? binding.linux);
}

export function editorKeymap(platform: "mac" | "other"): KeyBinding[] {
  const dropped: readonly string[] = [...APP_KEYS, ...DROPPED[platform]];
  const bindings: KeyBinding[] = [
    { key: "Ctrl-g", run: gotoLine, preventDefault: true },
    ...closeBracketsKeymap,
    ...defaultKeymap,
    ...historyKeymap,
    ...searchKeymap,
    indentWithTab,
  ];
  const out: KeyBinding[] = [];
  for (const binding of bindings) {
    const name = nameOn(binding, platform);
    if (!name || dropped.includes(name)) continue;
    const { mac: _mac, win: _win, linux: _linux, run, shift, ...rest } = binding;
    out.push({ ...rest, key: name, run: run && guard(run), shift: shift && guard(shift) });
  }
  return out;
}
