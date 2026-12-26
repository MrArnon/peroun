import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { type ComponentType, lazy, useEffect } from "react";
import { expect, vi } from "vitest";
import type { EditorProps } from "../../src/editor/types";
import type { ExplorerProps } from "../../src/explorer/ExplorerSlot";
import type { QuickOpenProps } from "../../src/quickopen/QuickOpenSlot";
import type { SearchProps } from "../../src/search/SearchSlot";
import type { KindViewProps, ViewerTabProps } from "../../src/viewer/types";
import { mocks } from "../workspace/helpers";

export const BETA = "/r/src/beta.ts";
export const ALPHA = "/r/a.ts";
export const QUIT = "editor://quit-requested";

type Slots = {
  viewers: Map<string, ViewerTabProps>;
  explorer: ExplorerProps | null;
  search: SearchProps | null;
  quickOpen: QuickOpenProps | null;
};

export const seen: Slots = { viewers: new Map(), explorer: null, search: null, quickOpen: null };

export const resetSeen = () => {
  seen.viewers.clear();
  seen.explorer = null;
  seen.search = null;
  seen.quickOpen = null;
};

const text = (value: unknown) => (value === null || value === undefined ? "none" : String(value));

function FakeViewerSlot(p: ViewerTabProps) {
  seen.viewers.set(p.path, p);
  return (
    <div
      data-testid="fake-viewer-slot"
      data-path={p.path}
      data-line={text(p.line)}
      data-column={text(p.column)}
      data-mode={p.mode}
      data-cwd={text(p.cwd)}
      data-visible={String(p.visible)}
      data-agent-busy={String(p.agentBusy ?? false)}
    >
      {`Fake viewer for ${p.path}`}
    </div>
  );
}

function FakeExplorerSlot(p: ExplorerProps) {
  seen.explorer = p;
  return (
    <div data-testid="fake-explorer" data-visible={String(p.visible)}>
      {`Fake files for ${text(p.folder)}`}
    </div>
  );
}

function FakeSearchSlot(p: SearchProps) {
  seen.search = p;
  return (
    <div data-testid="fake-search" data-visible={String(p.visible)}>
      {`Fake search for ${text(p.folder)}`}
    </div>
  );
}

function FakeQuickOpenSlot(p: QuickOpenProps) {
  seen.quickOpen = p;
  if (!p.open) return null;
  return <div data-testid="fake-quick-open">Fake quick open</div>;
}

export const viewerSlotMock = () => ({ ViewerSlot: FakeViewerSlot, default: FakeViewerSlot });
export const explorerSlotMock = () => ({
  ExplorerSlot: FakeExplorerSlot,
  default: FakeExplorerSlot,
});
export const searchSlotMock = () => ({ SearchSlot: FakeSearchSlot, default: FakeSearchSlot });
export const quickOpenSlotMock = () => ({
  QuickOpenSlot: FakeQuickOpenSlot,
  default: FakeQuickOpenSlot,
});

type Handler = (event: { event: string; id: number; payload: unknown }) => void;
type Callback = (payload: unknown) => void;

const heard = new Map<string, Set<Handler>>();
const apiHeard = new Map<string, Callback>();

export const eventMock = () => ({
  listen: vi.fn((name: string, handler: Handler) => {
    const set = heard.get(name) ?? new Set<Handler>();
    set.add(handler);
    heard.set(name, set);
    return Promise.resolve(() => {
      set.delete(handler);
    });
  }),
});

const unlisten = Object.assign(() => {}, {
  // biome-ignore lint/suspicious/noThenProperty: callers may call it or await it
  then: (resolve?: (value: () => void) => unknown) => resolve?.(() => {}),
});

// The shared api mock, plus a recorder for any listener wrapper the tests do not name.
export const createEditApiMock = async () => {
  const { createApiMock } = await import("../workspace/helpers");
  createApiMock();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => {
          const mock = mocks[name];
          if (mock) return mock(...args);
          if (/^on[A-Z]/.test(name) && typeof args[0] === "function") {
            apiHeard.set(name, args[0] as Callback);
            return unlisten;
          }
          return undefined;
        };
      },
      has: (_t, name: string) => name in mocks,
    },
  );
};

export const resetEditorApi = () => {
  mocks.editorDirty = vi.fn().mockResolvedValue(undefined);
  mocks.editorExit = vi.fn().mockResolvedValue(undefined);
};

export const emit = (name: string, payload: unknown = null) =>
  act(() => {
    for (const handler of [...(heard.get(name) ?? [])]) handler({ event: name, id: 1, payload });
  });

export const listening = (name: string) => (heard.get(name)?.size ?? 0) > 0;

// A native menu report of an action, however the workspace subscribes to it.
export const menu = (action: string) =>
  act(() => {
    for (const [name, set] of heard) {
      if (!/menu/i.test(name)) continue;
      for (const handler of [...set]) handler({ event: name, id: 1, payload: action });
    }
    for (const [name, callback] of apiHeard) if (/menu/i.test(name)) callback(action);
  });

export const quitRequested = async () => {
  await waitFor(() => expect(listening(QUIT)).toBe(true));
  await emit(QUIT);
};

type Mods = { metaKey?: boolean; ctrlKey?: boolean; shiftKey?: boolean; altKey?: boolean };

export const ev = (key: string, mods: Mods = {}) => ({
  key,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...mods,
});

export const press = (key: string, code: string, mods: Mods, target: Element = document.body) =>
  act(() => {
    fireEvent.keyDown(target, { key, code, ...mods });
  });

export const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));

export const showFiles = async () => {
  if (seen.explorer?.visible) return;
  fireEvent.click(activity().getByRole("button", { name: "Files" }));
  await waitFor(() => expect(seen.explorer?.visible).toBe(true));
};

export const viewerProps = (path: string) => {
  const props = seen.viewers.get(path);
  if (!props) throw new Error(`no viewer tab for ${path}`);
  return props;
};

export const dialogText = (n: number) => new RegExp(`${n} files have unsaved changes`);

export const button = (name: string | RegExp) => screen.getByRole("button", { name });

export const DONT_SAVE = /^Don.t Save$/;

export const showSearch = async () => {
  if (seen.search?.visible) return;
  fireEvent.click(activity().getByRole("button", { name: "Search" }));
  await waitFor(() => expect(seen.search?.visible).toBe(true));
};

const KINDS = ["code", "markdown", "html", "image", "pdf", "table", "notebook", "docx", "pptx"];

function FakeKindView(props: KindViewProps) {
  const { onTopLine } = props;
  useEffect(() => {
    onTopLine?.(7);
  }, [onTopLine]);
  return <div data-testid="fake-kind-view">{`Fake ${props.file.kind} view`}</div>;
}

function FakeEditor(props: EditorProps) {
  return (
    <div data-testid="fake-editor" data-path={props.path} data-line={text(props.line)}>
      Fake editor
    </div>
  );
}

type Loaded<P> = { default: ComponentType<P> };

export const kindsMock = () => ({
  VIEWS: Object.fromEntries(
    KINDS.map((kind) => [
      kind,
      lazy(() => Promise.resolve<Loaded<KindViewProps>>({ default: FakeKindView })),
    ]),
  ),
  EDITABLE: new Set(["code", "markdown", "html"]),
  EDITOR: lazy(() => Promise.resolve<Loaded<EditorProps>>({ default: FakeEditor })),
});
