import { type ReactNode, type Ref, useEffect, useImperativeHandle, useRef, useState } from "react";
import { ActivityBar, VIEW_TITLE, type View } from "./ActivityBar";
import { ExtensionsShown } from "./ExtensionsSlot";
import { Sidebar } from "./Sidebar";

const FOCUSABLE = 'input, textarea, select, [role="tree"]';

export type ShellHandle = {
  toggleSidebar: () => void;
  focusSearch: () => void;
  showView: (view: View) => void;
};

type Props = {
  sessions: ReactNode;
  sessionActions?: ReactNode;
  settings: ReactNode;
  extensions: ReactNode;
  config?: ReactNode;
  files: ReactNode;
  search: ReactNode;
  // The shown view, null when the sidebar is closed.
  onView?: (view: View | null) => void;
  problems?: number;
  status: ReactNode;
  children: ReactNode;
  ref?: Ref<ShellHandle>;
};

export function Shell(props: Props) {
  const { sessions, sessionActions, settings, extensions, config, files, search } = props;
  const { problems, status, children, ref, onView } = props;
  const [view, setView] = useState<View>("sessions");
  const [open, setOpen] = useState(true);
  const [seen, setSeen] = useState<ReadonlySet<View>>(() => new Set());
  const [searchRequest, setSearchRequest] = useState(0);
  const [focusRequest, setFocusRequest] = useState(0);
  const sessionsView = useRef<HTMLDivElement>(null);
  const views = useRef<Partial<Record<View, HTMLDivElement | null>>>({});
  const viewListener = useRef(onView);
  viewListener.current = onView;
  const shown = open ? view : null;

  const show = (next: View) => {
    setView(next);
    setOpen(true);
    setSeen((old) => (old.has(next) ? old : new Set(old).add(next)));
  };

  useImperativeHandle(ref, () => ({
    toggleSidebar: () => setOpen((o) => !o),
    focusSearch: () => {
      setView("sessions");
      setOpen(true);
      setSearchRequest((n) => n + 1);
    },
    showView: (next) => {
      show(next);
      setFocusRequest((n) => n + 1);
    },
  }));

  useEffect(() => {
    viewListener.current?.(shown);
  }, [shown]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: runs once per request
  useEffect(() => {
    if (focusRequest === 0) return;
    const root = view === "sessions" ? sessionsView.current : views.current[view];
    if (!root) return;
    const target = () => root.querySelector<HTMLElement>(FOCUSABLE);
    const found = target();
    if (found) {
      found.focus();
      return;
    }
    // A lazy view shows its fallback first; focus its field once it renders.
    const before = document.activeElement;
    const moved = () => {
      const now = document.activeElement;
      return !!now && now !== before && now !== document.body && !root.contains(now);
    };
    const observer = new MutationObserver(() => {
      if (root.closest("[hidden]") || moved()) {
        observer.disconnect();
        return;
      }
      const late = target();
      if (!late) return;
      observer.disconnect();
      late.focus();
    });
    observer.observe(root, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [focusRequest]);

  useEffect(() => {
    if (searchRequest === 0) return;
    const input = sessionsView.current?.querySelector<HTMLInputElement>('input[type="search"]');
    input?.focus();
    input?.select();
  }, [searchRequest]);

  const select = (next: View) => {
    if (open && next === view) setOpen(false);
    else show(next);
  };
  const kept = (name: "files" | "search" | "extensions" | "config", node: ReactNode) =>
    seen.has(name) && (
      <div
        className="sidebar-view"
        hidden={view !== name}
        ref={(el) => {
          views.current[name] = el;
        }}
      >
        {node}
      </div>
    );

  return (
    <>
      <ActivityBar active={open ? view : null} onSelect={select} problems={problems} />
      <Sidebar
        title={VIEW_TITLE[view]}
        hidden={!open}
        actions={view === "sessions" ? sessionActions : null}
      >
        {/* Kept mounted so search text and selection survive a view switch. */}
        <div className="sidebar-view" hidden={view !== "sessions"} ref={sessionsView}>
          {sessions}
        </div>
        {kept("files", files)}
        {kept("search", search)}
        {kept(
          "extensions",
          <ExtensionsShown value={open && view === "extensions"}>{extensions}</ExtensionsShown>,
        )}
        {kept("config", config)}
        {view === "settings" && (
          <div
            className="sidebar-view"
            ref={(el) => {
              views.current.settings = el;
            }}
          >
            {settings}
          </div>
        )}
      </Sidebar>
      {children}
      {status}
    </>
  );
}
