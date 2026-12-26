import { type EditorView, runScopeHandlers } from "@codemirror/view";

const EMPTY_RECT = {
  x: 0,
  y: 0,
  width: 0,
  height: 0,
  top: 0,
  right: 0,
  bottom: 0,
  left: 0,
  toJSON: () => ({}),
};

function emptyRects(): DOMRectList {
  const list = {
    length: 0,
    item: () => null,
    [Symbol.iterator]: function* () {},
  };
  return list as unknown as DOMRectList;
}

// The test DOM has no layout: without these the library throws from its measure cycle.
export function stubLayout(): void {
  const proto = Range.prototype as unknown as Record<string, unknown>;
  Object.defineProperty(proto, "getClientRects", {
    configurable: true,
    writable: true,
    value: emptyRects,
  });
  Object.defineProperty(proto, "getBoundingClientRect", {
    configurable: true,
    writable: true,
    value: () => ({ ...EMPTY_RECT }) as DOMRect,
  });
}

type Mods = { shift?: boolean; alt?: boolean; mod?: boolean; ctrl?: boolean };

// The test DOM's platform is empty, so the library reads "Mod" as Ctrl.
export function key(view: EditorView, name: string, mods: Mods = {}): boolean {
  const event = new KeyboardEvent("keydown", {
    key: name,
    shiftKey: mods.shift ?? false,
    altKey: mods.alt ?? false,
    ctrlKey: (mods.mod ?? false) || (mods.ctrl ?? false),
    bubbles: true,
    cancelable: true,
  });
  return runScopeHandlers(view, event, "editor");
}

export async function awaitLibrary(): Promise<void> {
  await import("../../src/editor/library");
  for (let i = 0; i < 5; i++) await Promise.resolve();
}
