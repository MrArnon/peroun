import { type ReactNode, useState } from "react";
import { ActivityBar, VIEW_TITLE, type View } from "./ActivityBar";
import { Sidebar } from "./Sidebar";

type Props = {
  sessions: ReactNode;
  sessionActions?: ReactNode;
  settings: ReactNode;
  status: ReactNode;
  children: ReactNode;
};

export function Shell({ sessions, sessionActions, settings, status, children }: Props) {
  const [view, setView] = useState<View>("sessions");
  const [open, setOpen] = useState(true);

  const select = (next: View) => {
    if (open && next === view) setOpen(false);
    else {
      setView(next);
      setOpen(true);
    }
  };

  return (
    <>
      <ActivityBar active={open ? view : null} onSelect={select} />
      <Sidebar
        title={VIEW_TITLE[view]}
        hidden={!open}
        actions={view === "sessions" ? sessionActions : null}
      >
        {/* Kept mounted so search text and selection survive a view switch. */}
        <div className="sidebar-view" hidden={view !== "sessions"}>
          {sessions}
        </div>
        {view === "settings" && <div className="sidebar-view">{settings}</div>}
      </Sidebar>
      {children}
      {status}
    </>
  );
}
