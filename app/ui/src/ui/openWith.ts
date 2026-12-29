import {
  createElement as h,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { openWithPick, revealPath, viewerClose, viewerOpen, viewerOpenDefault } from "../api";
import { ContextMenu, type MenuChoice } from "../explorer/ContextMenu";
import "../explorer/explorer.css";
import { currentPlatform } from "../keyboard";
import type { OpenFile } from "../viewer/openFile";

const NOTICE_MS = 6000;

const messageOf = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function canOpenWith(): boolean {
  return currentPlatform() === "mac" || /Win/.test(navigator.platform || navigator.userAgent);
}

let floating: HTMLElement | undefined;

// For a caller with no notice of its own, such as the tree's menu.
function floatNotice(text: string) {
  floating?.remove();
  const el = document.createElement("p");
  el.setAttribute("role", "alert");
  el.className = "open-with-notice";
  el.style.cssText =
    "position:fixed;z-index:5;right:var(--space-3);bottom:var(--space-3);margin:0;padding:var(--space-2) var(--space-3);border:1px solid var(--border-strong);border-radius:var(--radius-card);background:var(--surface-1-bg);color:var(--surface-1-fg)";
  el.textContent = text;
  document.body.append(el);
  floating = el;
  setTimeout(() => el.remove(), NOTICE_MS);
}

/** `id()` opens a viewer id for this pick alone; it is closed once the pick answers. */
export function openWithChoices(
  id: () => Promise<string>,
  notice: (text: string) => void = floatNotice,
): MenuChoice[] {
  if (!canOpenWith()) return [];
  const run = async () => {
    let opened: string;
    try {
      opened = await id();
    } catch (e) {
      return notice(messageOf(e));
    }
    try {
      await openWithPick(opened);
    } catch (e) {
      notice(messageOf(e));
    }
    await viewerClose(opened).catch(() => {});
  };
  return [{ key: "open-with", label: "Open with…", run: () => void run() }];
}

type LinkMenuProps = {
  at: { x: number; y: number };
  path: string;
  line: number | null;
  openFile: OpenFile | null;
  onClose: (refocus: boolean) => void;
};

let shown = 0;

/** The menu for a chat file link `link`, at the pointer or, from the keyboard, below the link. */
export function linkMenu(
  link: HTMLElement,
  point: { clientX: number; clientY: number } | null,
  path: string,
  line: number | null,
  openFile: OpenFile | null,
): ReactNode {
  const box = link.getBoundingClientRect();
  const at = point ? { x: point.clientX, y: point.clientY } : { x: box.left, y: box.bottom };
  const onClose = (refocus: boolean) => refocus && link.focus();
  shown += 1;
  return h(LinkMenu, { key: shown, at, path, line, openFile, onClose });
}

// It stays mounted after closing, to show a failure's notice.
function LinkMenu({ at, path, line, openFile, onClose }: LinkMenuProps) {
  const [open, setOpen] = useState(true);
  const [notice, setNotice] = useState<string | null>(null);
  const closed = useRef(onClose);
  closed.current = onClose;
  const close = useCallback((refocus: boolean) => {
    setOpen(false);
    closed.current(refocus);
  }, []);

  useEffect(() => {
    if (notice === null) return;
    const timer = setTimeout(() => setNotice(null), NOTICE_MS);
    return () => clearTimeout(timer);
  }, [notice]);

  const attempt = (work: () => Promise<unknown>) => () => {
    setNotice(null);
    work().catch((e) => setNotice(messageOf(e)));
  };
  const throughViewer = (act: (id: string) => Promise<void>) =>
    attempt(async () => {
      const file = await viewerOpen(path);
      try {
        await act(file.id);
      } finally {
        await viewerClose(file.id).catch(() => {});
      }
    });
  const choices: MenuChoice[] = [
    { key: "default", label: "Open in the default app", run: throughViewer(viewerOpenDefault) },
    ...openWithChoices(() => viewerOpen(path).then((f) => f.id), setNotice),
    { key: "reveal", label: "Show in folder", run: attempt(() => revealPath(path)) },
    {
      key: "copy",
      label: "Copy path",
      hint: path,
      run: attempt(() => navigator.clipboard.writeText(path)),
    },
  ];
  if (openFile) {
    const run = () => openFile(path, line === null ? {} : { line });
    choices.unshift({ key: "peroun", label: "Open in Peroun", run });
  }

  if (!open && notice === null) return null;
  return h(
    "span",
    { className: "file-menu" },
    open &&
      createPortal(h(ContextMenu, { label: "File", at, choices, onClose: close }), document.body),
    notice !== null && h("span", { role: "status", className: "explorer-notice" }, notice),
  );
}
