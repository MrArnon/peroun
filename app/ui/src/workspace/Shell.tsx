import { type ReactNode, type Ref, useEffect, useImperativeHandle, useRef, useState } from "react";
import { ActivityBar, VIEW_TITLE, type View } from "./ActivityBar";
import { ExtensionsShown } from "./ExtensionsSlot";
import { Sidebar } from "./Sidebar";

export type ShellHandle = { toggleSidebar: () => void; focusSearch: () => void };

type Props = {
  sessions: ReactNode;
  sessionActions?: ReactNode;
  settings: ReactNode;
  extensions: ReactNode;
  problems?: number;
  status: ReactNode;
  children: ReactNode;
  ref?: Ref<ShellHandle>;
};

export function Shell(props: Props) {
  const { sessions, sessionActions, settings, extensions, problems, status, children, ref } = props;
  const [view, setView] = useState<View>("sessions");
  const [open, setOpen] = useState(true);
  const [extensionsSeen, setExtensionsSeen] = useState(false);
  const [searchRequest, setSearchRequest] = useState(0);
  const sessionsView = useRef<HTMLDivElement>(null);

  useImperativeHandle(ref, () => ({
    toggleSidebar: () => setOpen((o) => !o),
    focusSearch: () => {
      setView("sessions");
      setOpen(true);
      setSearchRequest((n) => n + 1);
    },
  }));

  useEffect(() => {
    if (searchRequest === 0) return;
    const input = sessionsView.current?.querySelector<HTMLInputElement>('input[type="search"]');
    input?.focus();
    input?.select();
  }, [searchRequest]);

  const select = (next: View) => {
    if (open && next === view) setOpen(false);
    else {
      setView(next);
      setOpen(true);
      if (next === "extensions") setExtensionsSeen(true);
    }
  };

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
        {extensionsSeen && (
          <div className="sidebar-view" hidden={view !== "extensions"}>
            <ExtensionsShown value={open && view === "extensions"}>{extensions}</ExtensionsShown>
          </div>
        )}
        {view === "settings" && <div className="sidebar-view">{settings}</div>}
      </Sidebar>
      {children}
      {status}
    </>
  );
}
