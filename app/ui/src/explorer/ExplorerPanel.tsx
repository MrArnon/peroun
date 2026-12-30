import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { viewerClose, viewerOpen, viewerOpenDefault } from "../api";
import { visibleText } from "../changes/visible";
import { treeBoxes } from "../chat/treeDrop";
import { currentPlatform } from "../keyboard";
import { terminalTargetsNow } from "../terminalTargets";
import { openWithChoices } from "../ui/openWith";
import { viewerReveal } from "../viewer/viewerApi";
import type { DropTarget } from "../workspace/treeDrag/treeDrag";
import { ContextMenu, type MenuChoice } from "./ContextMenu";
import type { ExplorerProps } from "./ExplorerSlot";
import "./explorer.css";
import { type Item, rowsOf } from "./rows";
import { type FileAct, Tree } from "./Tree";
import { fullPath, messageOf, useFolders } from "./useFolders";

type At = { x: number; y: number };
type Menu = { kind: "folders"; at: At } | { kind: "item"; item: Item; at: At };
type Actions = typeof import("./actions/FileActions");

let actions: Actions | null = null;
const loadActions = async () => {
  actions ??= await import("./actions/FileActions");
  return actions;
};

const KEYS = {
  mac: ["⌥⌘N", "⇧⌥⌘N", "F2", "⌘⌫"],
  other: ["Alt+N", "Alt+Shift+N", "F2", "Delete"],
};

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
  const { model, version, refresh, setOpen, retry, carry } = useFolders(folder, visible, epoch);
  const [picked, setPicked] = useState<{ folder: string | null; rel: string } | null>(null);
  const selected = picked?.folder === folder ? picked.rel : null;
  const [menu, setMenu] = useState<Menu | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [hint, setHint] = useState(() => !hintSeen());
  const [held, setDoing] = useState<{
    act: FileAct;
    it: Item | null;
    folder: string | null;
  } | null>(null);
  // An action started in one folder never acts in another.
  const doing = held?.folder === folder ? held : null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: cleared when the folder changes
  useEffect(() => setDoing(null), [folder]);
  const [mod, setMod] = useState<Actions | null>(actions);
  const [focus, setFocus] = useState<{ rel: string; n: number } | null>(null);
  const mac = currentPlatform() === "mac";
  const panel = useRef<HTMLElement>(null);
  const chooser = useRef<HTMLButtonElement>(null);
  const opener = useRef<HTMLElement | null>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: the model changes in place
  const rows = useMemo(() => rowsOf(model), [model, version]);
  const items = useRef<Item[]>([]);
  items.current = rows.filter((r): r is Item => r.type === "item");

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
        targets: () => [...folderTargets(it), ...dropTargets(dropped)],
      });
    });
  };

  const copy = (text: string) => attempt(() => navigator.clipboard.writeText(text));

  const focusOn = (rel: string) => setFocus((f) => ({ rel, n: (f?.n ?? 0) + 1 }));
  const back = (it: Item | null) => {
    setDoing(null);
    if (it) focusOn(it.rel);
    else opener.current?.focus();
  };
  const ctx = () => ({
    cwd: folder ?? "",
    root: model.root ?? folder ?? "",
    openFile,
    onRetarget: props.onRetarget,
    reload: (from?: string, to?: string) => {
      if (from !== undefined && to !== undefined) carry(from, to);
      refresh();
    },
    select: (rel: string) => {
      setPicked({ folder, rel });
      focusOn(rel);
    },
    open: (rel: string) => setOpen(rel, true),
    shown: () => items.current.map((r) => r.rel),
    notice: setNotice,
  });

  const fileAct = (act: FileAct, it: Item | null) => {
    if (it?.ghost) return;
    setNotice(null);
    loadActions().then(
      (m) => {
        setMod(m);
        if (act === "delete") {
          if (it) void m.remove(ctx(), it.rel).then((gone) => gone || focusOn(it.rel));
          return;
        }
        if ((act === "file" || act === "folder") && it?.kind === "folder") setOpen(it.rel, true);
        setDoing({ act, it, folder });
      },
      (e) => setNotice(messageOf(e)),
    );
  };

  const fromBar = (el: HTMLElement, act: FileAct) => {
    opener.current = el;
    fileAct(act, null);
  };

  const moveTo = (it: Item, into: string) =>
    void loadActions().then(
      (m) => m.move(ctx(), it.rel, into),
      (e) => setNotice(messageOf(e)),
    );

  // Never its own folder, nor itself or a folder inside it.
  const skipFor = (it: Item) => (rel: string) =>
    rel === (it.parent ?? "") || rel === it.rel || rel.startsWith(`${it.rel}/`);

  const folderTargets = (it: Item): DropTarget[] => {
    const skip = skipFor(it);
    const onMove = (rel: string) => moveTo(it, rel);
    const rowsNow = panel.current?.querySelectorAll<HTMLElement>("[data-index]") ?? [];
    const out = Array.from(rowsNow).flatMap((el): DropTarget[] => {
      const row = items.current[Number(el.dataset.index)];
      return row?.kind === "folder" && !row.ghost && !skip(row.rel)
        ? [{ el, kind: "folder", rel: row.rel, onMove }]
        : [];
    });
    const top = chooser.current;
    return top && !skip("") ? [...out, { el: top, kind: "folder", rel: "", onMove }] : out;
  };

  const fileChoices = (it: Item): MenuChoice[] => {
    if (it.ghost) return [];
    const k = mac ? KEYS.mac : KEYS.other;
    const run = (act: FileAct) => () => fileAct(act, it);
    const add: MenuChoice[] =
      it.kind === "folder"
        ? [
            { key: "new-file", label: "New file…", hint: k[0], run: run("file") },
            { key: "new-folder", label: "New folder…", hint: k[1], run: run("folder") },
          ]
        : [];
    return [
      ...add,
      { key: "rename", label: "Rename…", hint: k[2], run: run("rename") },
      { key: "move", label: "Move to…", run: run("move") },
      { key: "delete", label: "Delete", hint: k[3], run: run("delete") },
    ];
  };

  const choicesFor = (it: Item): MenuChoice[] => {
    const openable = it.kind === "link" ? it.inside : it.kind === "file" && !it.ghost;
    const open = (side: boolean) => () =>
      openFile(pathOf(it), side ? { edit: true, side: true } : { edit: true });
    const copies = [
      { key: "path", label: "Copy path", run: () => copy(pathOf(it)) },
      { key: "rel", label: "Copy relative path", run: () => copy(it.rel) },
    ];
    if (!openable) return [...fileChoices(it), ...copies];
    return [
      { key: "open", label: "Open", run: open(false) },
      { key: "side", label: "Open to the side", run: open(true) },
      ...fileChoices(it),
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

  const knownFolders = () =>
    [...model.levels].flatMap(([rel, level]) =>
      level.state === "ok"
        ? level.list.entries
            .filter((e) => e.kind === "folder")
            .map((e) => (rel ? `${rel}/${e.name}` : e.name))
        : [],
    );

  const nameField = () => {
    if (!mod || !doing) return null;
    const { act, it } = doing;
    const c = ctx();
    const done = (ok: boolean) => (ok ? setDoing(null) : back(it));
    // Leaving the field for another place keeps focus there.
    const cancel = (left?: boolean) => (left ? setDoing(null) : back(it));
    if (act === "rename") {
      if (!it) return null;
      const to = (name: string) => (it.parent ? `${it.parent}/${name}` : name);
      return {
        rel: it.rel,
        replace: true,
        node: (
          <mod.NameField
            key={`rename:${it.rel}`}
            label={`New name for ${it.name}`}
            value={it.name}
            whole={it.kind !== "file"}
            depth={it.depth}
            submit={(name) => mod.relocate(c, it.rel, to(name)).then(done)}
            cancel={cancel}
          />
        ),
      };
    }
    if (act !== "file" && act !== "folder") return null;
    const inside = it?.kind === "folder";
    const parent = it ? (inside ? it.rel : (it.parent ?? "")) : "";
    return {
      rel: parent,
      replace: false,
      node: (
        <mod.NameField
          key={`${act}:${parent}`}
          label={act === "file" ? "New file name" : "New folder name"}
          value=""
          whole
          depth={it ? it.depth + (inside ? 1 : 0) : 1}
          submit={(name) => mod.create(c, parent, name, act).then(done)}
          cancel={cancel}
        />
      ),
    };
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
        <button type="button" onClick={(e) => fromBar(e.currentTarget, "file")}>
          New file
        </button>
        <button type="button" onClick={(e) => fromBar(e.currentTarget, "folder")}>
          New folder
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
        onAct={fileAct}
        mac={mac}
        field={nameField()}
        focus={focus}
      />
      {mod && doing?.act === "move" && doing.it && (
        <mod.MoveList
          key={folder}
          cwd={folder}
          name={doing.it.name}
          top={baseName(folder)}
          known={knownFolders()}
          skip={skipFor(doing.it)}
          pick={(rel) => {
            const it = doing.it as Item;
            setDoing(null);
            mod.move(ctx(), it.rel, rel);
          }}
          cancel={(left) => (left ? setDoing(null) : back(doing.it))}
        />
      )}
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
