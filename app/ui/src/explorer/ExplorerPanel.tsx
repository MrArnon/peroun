import { useCallback, useMemo, useRef, useState } from "react";
import { viewerClose, viewerOpen, viewerOpenDefault } from "../api";
import { visibleText } from "../changes/visible";
import { treeBoxes } from "../chat/treeDrop";
import { terminalTargetsNow } from "../terminalTargets";
import { openWithChoices } from "../ui/openWith";
import { viewerReveal } from "../viewer/viewerApi";
import type { DropTarget } from "../workspace/treeDrag/treeDrag";
import { ContextMenu, type MenuChoice } from "./ContextMenu";
import type { ExplorerProps } from "./ExplorerSlot";
import "./explorer.css";
import { type Item, rowsOf } from "./rows";
import { Tree } from "./Tree";
import { fullPath, messageOf, useFolders } from "./useFolders";

type At = { x: number; y: number };
type Menu = { kind: "folders"; at: At } | { kind: "item"; item: Item; at: At };

const HINT_KEY = "peroun.treeDragHintSeen";

function hintSeen(): boolean {
  try {
    return localStorage.getItem(HINT_KEY) === "1";
  } catch {
    return false;
  }
}

function dropTargets(done: () => void): DropTarget[] {
  const then =
    <A,>(f: (a: A) => void) =>
    (a: A) => {
      done();
      f(a);
    };
  const boxes = [...treeBoxes].flatMap(([box, t]): DropTarget[] =>
    box.current
      ? [
          {
            ...t.current,
            el: box.current,
            kind: "box",
            onAttach: then(t.current.onAttach),
            onInsert: then(t.current.onInsert),
          },
        ]
      : [],
  );
  const panes = Array.from(
    document.querySelectorAll<HTMLElement>(".pane[data-pane-id]"),
    (el): DropTarget => ({ el, kind: "pane", paneId: Number(el.dataset.paneId) }),
  );
  const terminals = terminalTargetsNow().map(
    (t): DropTarget => ({ el: t.el, kind: "terminal", onInsert: then(t.onInsert) }),
  );
  return [...boxes, ...terminals, ...panes];
}

const baseName = (path: string) =>
  path
    .replace(/[\\/]+$/, "")
    .split(/[\\/]/)
    .pop() || path;

export function ExplorerPanel(props: ExplorerProps) {
  const { folder, folders, onFolder, openFile, epoch, visible } = props;
  const { model, version, refresh, setOpen, retry } = useFolders(folder, visible, epoch);
  const [picked, setPicked] = useState<{ folder: string | null; rel: string } | null>(null);
  const selected = picked?.folder === folder ? picked.rel : null;
  const [menu, setMenu] = useState<Menu | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [hint, setHint] = useState(() => !hintSeen());
  const panel = useRef<HTMLElement>(null);
  const chooser = useRef<HTMLButtonElement>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: the model changes in place
  const rows = useMemo(() => rowsOf(model), [model, version]);

  const closeMenu = useCallback((refocus: boolean) => {
    setMenu((m) => {
      if (m && refocus) {
        const target =
          m.kind === "folders"
            ? chooser.current
            : panel.current?.querySelector<HTMLElement>('[aria-selected="true"]');
        queueMicrotask(() => target?.focus());
      }
      return null;
    });
  }, []);

  const pathOf = (it: Item) => fullPath(model.root ?? folder ?? "", it.rel);

  const attempt = (work: () => Promise<unknown>) => {
    setNotice(null);
    work().catch((e) => setNotice(messageOf(e)));
  };

  const throughViewer = (it: Item, act: (id: string) => Promise<void>) =>
    attempt(async () => {
      const file = await viewerOpen(pathOf(it));
      try {
        await act(file.id);
      } finally {
        await viewerClose(file.id).catch(() => {});
      }
    });

  const dropped = () => {
    setHint(false);
    try {
      localStorage.setItem(HINT_KEY, "1");
    } catch {}
  };

  const press = (it: Item, e: PointerEvent, held: () => boolean) => {
    if (it.ghost || (it.kind === "link" && !it.inside)) return;
    const dragged = {
      path: pathOf(it),
      kind: it.open === null ? ("file" as const) : ("folder" as const),
      name: it.name,
    };
    void import("../workspace/treeDrag/treeDrag").then((m) => {
      if (!held()) return;
      m.startTreeDrag(e, dragged, {
        openFile: (path, opts) => {
          dropped();
          openFile(path, opts);
        },
        targets: () => dropTargets(dropped),
      });
    });
  };

  const copy = (text: string) => attempt(() => navigator.clipboard.writeText(text));

  const choicesFor = (it: Item): MenuChoice[] => {
    const openable = it.kind === "link" ? it.inside : it.kind === "file" && !it.ghost;
    const open = (side: boolean) => () =>
      openFile(pathOf(it), side ? { edit: true, side: true } : { edit: true });
    const copies = [
      { key: "path", label: "Copy path", run: () => copy(pathOf(it)) },
      { key: "rel", label: "Copy relative path", run: () => copy(it.rel) },
    ];
    if (!openable) return copies;
    return [
      { key: "open", label: "Open", run: open(false) },
      { key: "side", label: "Open to the side", run: open(true) },
      ...copies,
      { key: "reveal", label: "Show in folder", run: () => throughViewer(it, viewerReveal) },
      {
        key: "default",
        label: "Open in default app",
        run: () => throughViewer(it, viewerOpenDefault),
      },
      // The id stays open: ui/openWith.ts closes it once the pick answers.
      ...openWithChoices(() => viewerOpen(pathOf(it)).then((f) => f.id)),
    ];
  };

  if (folder === null) {
    return (
      <section className="explorer" aria-label="Files">
        <p className="explorer-empty">Open a session or a repository to see its files</p>
      </section>
    );
  }

  return (
    <section ref={panel} className="explorer" aria-label="Files">
      <div className="explorer-head">
        <button
          ref={chooser}
          type="button"
          className="explorer-folder"
          title={folder}
          aria-haspopup="menu"
          aria-expanded={menu?.kind === "folders"}
          onClick={(e) => {
            const box = e.currentTarget.getBoundingClientRect();
            setMenu({ kind: "folders", at: { x: box.left, y: box.bottom } });
          }}
        >
          {visibleText(baseName(folder))}
          <span aria-hidden="true"> ▾</span>
        </button>
        <button type="button" onClick={refresh}>
          Refresh
        </button>
      </div>
      {hint && (
        <p className="explorer-hint">
          Drag a file to a message box to attach it, with Shift to mention it.
        </p>
      )}
      {notice && (
        <p role="alert" className="explorer-notice">
          {notice}
        </p>
      )}
      <Tree
        rows={rows}
        selected={selected}
        onSelect={(rel) => setPicked({ folder, rel })}
        onToggle={setOpen}
        onOpen={(it) => openFile(pathOf(it), { edit: true })}
        onMenu={(item, at) => setMenu({ kind: "item", item, at })}
        onRetry={(rel) => void retry(rel)}
        onPress={press}
      />
      {menu && (
        <ContextMenu
          label={menu.kind === "folders" ? "Folders" : "File actions"}
          at={menu.at}
          onClose={closeMenu}
          choices={
            menu.kind === "folders"
              ? folders.map((f) => ({
                  key: f,
                  checked: f === folder,
                  label: (
                    <>
                      {visibleText(baseName(f))} <small>{visibleText(f)}</small>
                    </>
                  ),
                  run: () => onFolder(f),
                }))
              : choicesFor(menu.item)
          }
        />
      )}
    </section>
  );
}

export default ExplorerPanel;
