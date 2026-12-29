import { useEffect, useRef, useState } from "react";
import { vi } from "vitest";
import type { EditorHandle } from "../../src/editor/dirty";
import * as dirty from "../../src/editor/dirty";
import type { ViewerTabProps } from "../../src/viewer/types";

type Parked = { text: string };
type Handle = EditorHandle & { saveAs: ReturnType<typeof vi.fn> };

export const DISK = "fake disk text\n";

export const editors = {
  props: new Map<string, ViewerTabProps>(),
  // The handle found under a path when its editor mounted, before it took the parked state.
  waiting: new Map<string, EditorHandle | null>(),
  handles: new Map<string, Handle>(),
};

export const resetEditors = () => {
  editors.props.clear();
  editors.waiting.clear();
  editors.handles.clear();
};

// Parks its text on unmount when edited and takes a parked text on mount, as the editor does.
function FakeEditor({ path }: { path: string }) {
  const [text, setText] = useState<string | null>(null);
  const kept = useRef<string>(DISK);
  useEffect(() => {
    editors.waiting.set(path, dirty.editorFor(path));
    const parked = dirty.unpark(path) as Parked | null;
    kept.current = parked?.text ?? DISK;
    setText(kept.current);
    const handle: Handle = {
      save: vi.fn(async () => true),
      discard: vi.fn(),
      blocked: () => null,
      saveAs: vi.fn(async () => {}),
    };
    editors.handles.set(path, handle);
    const unregister = dirty.registerEditor(path, handle);
    if (parked) dirty.setDirty(path, true);
    return () => {
      if (kept.current !== DISK) dirty.park(path, { text: kept.current }, handle);
      else unregister();
    };
  }, [path]);
  if (text === null) return null;
  return (
    <textarea
      aria-label={`Fake editor for ${path}`}
      value={text}
      onChange={(e) => {
        kept.current = e.target.value;
        setText(e.target.value);
        dirty.setDirty(path, e.target.value !== DISK);
      }}
    />
  );
}

function FakeViewerSlot(p: ViewerTabProps) {
  editors.props.set(p.path, p);
  return (
    <div
      data-testid="fake-viewer-slot"
      data-path={p.path}
      data-mode={p.mode}
      data-visible={String(p.visible)}
    >
      {p.mode === "edit" ? <FakeEditor path={p.path} /> : `Fake viewer for ${p.path}`}
    </div>
  );
}

export const viewerSlotMock = () => ({ ViewerSlot: FakeViewerSlot, default: FakeViewerSlot });
