import {
  type CSSProperties,
  type ReactNode,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { AgentBadge, AgentsContext, agentName, withMarks } from "../../agents/AgentBadge";
import { type AgentInfo, agentsList, agentsRefreshHistory } from "../../api";
import { type SessionMarks, sessionMarks, setSessionMarks } from "../sessionMeta";
import { RenameDialog } from "./RenameDialog";
import { RestartContext } from "./restartable";
import { FILTERS, type FilterProps, type ListMenuProps, type MenuProps } from "./SessionMenuSlot";

export { markRead } from "../sessionMeta";

type Item = {
  label: string;
  run: () => void;
  checked?: boolean;
  submenu?: boolean;
  code?: boolean;
  // id of the line saying why the item is off
  offBy?: string;
};

type ListProps = {
  label: string;
  items: Item[];
  header?: ReactNode;
  footer?: ReactNode;
  describedBy?: string;
  className: string;
  style?: CSSProperties;
  /** Pointer presses inside it leave the menu open; defaults to the menu itself. */
  keep?: HTMLElement | null;
  onClose: (back: boolean) => void;
};

function Menu(props: ListProps) {
  const { label, items, header, footer, describedBy, className, style, keep, onClose } = props;
  const ref = useRef<HTMLDivElement>(null);
  // Some engines blur a focused element as it is removed; that must not close what replaces it.
  const leaving = useRef(false);
  // A press on the opener blurs the menu first; the opener's own click then closes it.
  const pressedKeep = useRef(false);
  const close = useRef(onClose);
  close.current = onClose;
  const radio = items.some((i) => i.checked !== undefined);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (style) {
      const r = el.getBoundingClientRect();
      el.style.left = `${Math.max(0, Math.min(r.left, innerWidth - r.width))}px`;
      el.style.top = `${Math.max(0, Math.min(r.top, innerHeight - r.height))}px`;
    }
    (el.querySelector<HTMLElement>('[aria-checked="true"]') ?? el.querySelector("button"))?.focus();
    const away = (e: PointerEvent) => {
      pressedKeep.current = !!keep?.contains(e.target as Node);
      if (!(keep ?? el).contains(e.target as Node)) close.current(false);
    };
    // A press on the opener that ends without a click (released elsewhere, or cancelled) must
    // still close a menu that has lost focus.
    const up = (e: PointerEvent) => {
      const pressed = pressedKeep.current;
      pressedKeep.current = false;
      const clicks = e.type === "pointerup" && keep?.contains(e.target as Node);
      if (pressed && !clicks && !el.contains(document.activeElement)) close.current(false);
    };
    document.addEventListener("pointerdown", away);
    document.addEventListener("pointerup", up);
    document.addEventListener("pointercancel", up);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("pointerup", up);
      document.removeEventListener("pointercancel", up);
    };
  }, [keep, style]);

  const leave = (back: boolean) => {
    leaving.current = true;
    close.current(back);
  };

  return (
    <div
      ref={ref}
      role="menu"
      aria-label={label}
      aria-describedby={describedBy}
      className={className}
      style={style}
      onMouseDown={(e) => e.preventDefault()}
      onContextMenu={(e) => e.preventDefault()}
      onBlur={(e) => {
        const inside = (keep ?? ref.current)?.contains(e.relatedTarget as Node);
        if (!leaving.current && !pressedKeep.current && !inside) close.current(false);
      }}
      onKeyDown={(e) => {
        const all = [...(ref.current?.querySelectorAll("button") ?? [])];
        const n = all.length;
        const at = all.indexOf(document.activeElement as HTMLButtonElement);
        const moves: Record<string, number> = {
          ArrowDown: at + 1,
          ArrowUp: at - 1 + n,
          Home: 0,
          End: n - 1,
        };
        if (e.key === "Escape" || e.key === "Tab") leave(true);
        else if (e.key in moves) all[moves[e.key] % n]?.focus();
        else return;
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      {header}
      {items.map((i) => (
        <button
          key={i.label}
          type="button"
          {...(radio ? { role: "menuitemradio", "aria-checked": i.checked } : { role: "menuitem" })}
          aria-haspopup={i.submenu ? "menu" : undefined}
          aria-disabled={i.offBy ? true : undefined}
          aria-describedby={i.offBy}
          tabIndex={-1}
          onClick={() => {
            if (i.offBy) return;
            leaving.current = true;
            i.run();
          }}
        >
          {i.checked ? <span aria-hidden="true">✓ </span> : null}
          {i.code ? <code className="agent-badge">{i.label}</code> : i.label}
        </button>
      ))}
      {footer}
    </div>
  );
}

// A choice can move or remove the row, so it is found again by its session id.
function refocus(opener: HTMLElement, id: string) {
  const scope = opener.closest<HTMLElement>('[role="listbox"], section');
  const find = () =>
    opener.isConnected
      ? opener
      : ([...(scope?.querySelectorAll<HTMLElement>("[data-session-id]") ?? [])].find(
          (el) => el.dataset.sessionId === id,
        ) ?? scope);
  find()?.focus();
  setTimeout(() => find()?.focus());
}

// The hidden row's place goes to the next row, or the one above, or the list's search box.
function afterHide(opener: HTMLElement) {
  const nav = opener.closest<HTMLElement>("[data-history]");
  const rows = [...(nav?.querySelectorAll<HTMLElement>('[role="option"]') ?? [])];
  const at = rows.indexOf(opener);
  const next = (rows[at + 1] ?? rows[at - 1])?.dataset.sessionId;
  const go = () =>
    (
      [...(nav?.querySelectorAll<HTMLElement>('[role="option"]') ?? [])].find(
        (el) => next !== undefined && el !== opener && el.dataset.sessionId === next,
      ) ?? nav?.querySelector<HTMLElement>('input[type="search"]')
    )?.focus();
  go();
  return go;
}

export default function SessionMenu({ id, x, y, opener, onClose, onRestart }: MenuProps) {
  const [renaming, setRenaming] = useState(false);
  const agents = useContext(AgentsContext);
  // Another agent's session has no rename.
  const agent = opener.dataset.agent || agents.of(id);
  const agentHeader = useId();
  const busyLine = useId();
  const live = useContext(RestartContext)(id);
  const restart = onRestart && !agent ? live : undefined;
  // Only the history list leaves hidden sessions out.
  const listed = !!opener.closest("[data-history]");
  const [style] = useState(() => {
    const r = opener.getBoundingClientRect();
    return { left: x ?? r.left, top: y ?? r.bottom };
  });
  const done = () => {
    onClose();
    refocus(opener, id);
  };
  if (renaming) return <RenameDialog id={id} onClose={done} />;
  const m = sessionMarks(id);
  const toggle = (key: keyof Omit<SessionMarks, "at" | "name">, on: string, off: string) => {
    const set = m?.[key] === true;
    return {
      label: set ? off : on,
      run: () => {
        setSessionMarks(id, { [key]: !set });
        done();
      },
    };
  };
  return createPortal(
    <Menu
      label="Session"
      className="session-menu"
      style={style}
      describedBy={agent ? agentHeader : undefined}
      header={
        agent && (
          <div role="none" id={agentHeader} className="session-menu-agent">
            <AgentBadge agentId={agent} name={agentName(agents.list, agent)} />
          </div>
        )
      }
      items={[
        ...(agent ? [] : [{ label: "Rename…", run: () => setRenaming(true) }]),
        toggle("pinned", "Pin", "Unpin"),
        toggle("unread", "Mark as unread", "Mark as read"),
        toggle("archived", "Archive", "Unarchive"),
        ...(listed
          ? [
              {
                label: "Hide from the list",
                run: () => {
                  onClose();
                  const go = afterHide(opener);
                  import("../otherFolders").then(
                    (m) => {
                      m.hideSessions([id]);
                      setTimeout(go);
                    },
                    () => refocus(opener, id),
                  );
                },
              },
            ]
          : []),
        ...(restart
          ? [
              {
                label: "Restart session",
                offBy: restart.busy ? busyLine : undefined,
                run: () => {
                  done();
                  onRestart?.(restart.key);
                },
              },
            ]
          : []),
      ]}
      footer={
        restart?.busy && (
          <div role="none" id={busyLine} className="session-menu-agent">
            Stop the agent first
          </div>
        )
      }
      onClose={(back) => (back ? done() : onClose())}
    />,
    document.body,
  );
}

export function FilterList({ value, onChange, keep, onClose }: FilterProps) {
  return (
    <Menu
      label="Filter sessions"
      className="group-menu-list"
      keep={keep}
      items={FILTERS.map(([key, label]) => ({
        label,
        checked: key === value,
        run: () => {
          onChange(key);
          onClose(true);
        },
      }))}
      onClose={onClose}
    />
  );
}

const reportOf = (r: { supported: boolean; count: number }) =>
  r.supported
    ? `${r.count} ${r.count === 1 ? "session" : "sessions"}`
    : "This agent does not list its sessions";

// Consent given while starting a session, or a program installed since, is in a fresh list only.
function useFreshAgents(): readonly AgentInfo[] {
  const cached = useContext(AgentsContext).list;
  const [fresh, setFresh] = useState<readonly AgentInfo[] | null>(null);
  useEffect(() => {
    let alive = true;
    Promise.resolve()
      .then(agentsList)
      .then(
        (l) => alive && Array.isArray(l?.agents) && setFresh(l.agents),
        () => {},
      );
    return () => {
      alive = false;
    };
  }, []);
  return fresh ?? cached;
}

export function ListMenu({ keep, onReport, onRefreshing, onClose }: ListMenuProps) {
  const [picking, setPicking] = useState(false);
  const agents = useFreshAgents().filter((a) => a.found && a.consented);
  const refresh = (a: AgentInfo) => {
    onClose(true);
    onRefreshing?.();
    agentsRefreshHistory(a.id)
      .then((r) => onReport(`${withMarks(a.name)}: ${reportOf(r)}`))
      .catch((e: unknown) => onReport(e instanceof Error ? e.message : String(e)));
  };
  return picking ? (
    <Menu
      key="agents"
      label="Refresh agent sessions"
      className="group-menu-list"
      keep={keep}
      items={
        agents.length
          ? agents.map((a) => ({ label: withMarks(a.name), code: true, run: () => refresh(a) }))
          : [{ label: "No agent can list its sessions yet", run: () => onClose(true) }]
      }
      onClose={onClose}
    />
  ) : (
    <Menu
      key="top"
      label="Session list"
      className="group-menu-list"
      keep={keep}
      items={[{ label: "Refresh agent sessions…", submenu: true, run: () => setPicking(true) }]}
      onClose={onClose}
    />
  );
}
