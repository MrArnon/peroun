import { Fragment, type KeyboardEvent, type MouseEvent, useContext } from "react";
import { AgentsContext, agentName, shownAgent } from "../agents/AgentBadge";
import { Glyph } from "../chat/glyphs";
import { Icon, type IconName } from "../ui/icons";
import { AttentionMarker } from "./AttentionMarker";
import type { Attention } from "./attention";
import { domId, type Tab } from "./store";

const ICON: Record<Exclude<Tab["kind"], "changes">, IconName> = {
  start: "sessions",
  transcript: "transcript",
  chat: "chat",
  terminal: "terminal",
  viewer: "file",
};

export function tabTitle(t: Tab): string {
  if (t.kind === "start") return "Start";
  return t.title || (t.kind === "terminal" ? "Terminal" : "");
}

const sessionMark = (t: Tab) =>
  t.kind === "terminal" && !t.title && t.sessionId ? t.sessionId.slice(0, 8) : "";

const closeLabel = (t: Tab) => `Close ${[tabTitle(t), sessionMark(t)].filter(Boolean).join(" ")}`;

type Props = {
  label: string;
  tabs: Tab[];
  active: string | null;
  unseen: ReadonlySet<string>;
  attention: Readonly<Record<string, Attention>>;
  onActivate: (tabId: string) => void;
  onClose: (tab: Tab) => void;
  /** The tab being dragged, if any. */
  dragging?: string | null;
  /** Where a dragged tab would land in this strip, counted among the tabs other than it. */
  dropIndex?: number | null;
  onTabMouseDown?: (tabId: string, e: MouseEvent) => void;
  onMoveTab?: (tabId: string, by: -1 | 1) => void;
};

const DropMarker = () => (
  <span className="tab-drop-marker" data-drop-marker="tab" aria-hidden="true" />
);

export function TabStrip(props: Props) {
  const { label, tabs, active, unseen, attention, onActivate, onClose } = props;
  const { dragging = null, dropIndex = null } = props;
  const agents = useContext(AgentsContext);
  const tip = (t: Tab) => {
    if (t.kind === "viewer") return t.path;
    if (t.kind !== "chat") return undefined;
    const agent = agents.of(t.key);
    return agent ? `${t.cwd} · ${shownAgent(agentName(agents.list, agent) ?? agent)}` : t.cwd;
  };
  const onKeyDown = (e: KeyboardEvent<HTMLElement>) => {
    const el = e.target as HTMLElement;
    if (el.getAttribute("role") !== "tab") return;
    const ids = tabs.map((t) => t.id);
    if (e.altKey && e.shiftKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      e.preventDefault();
      const id = ids.find((t) => `tab-${domId(t)}` === el.id);
      if (id) props.onMoveTab?.(id, e.key === "ArrowLeft" ? -1 : 1);
      return;
    }
    const at = active ? ids.indexOf(active) : -1;
    let to = -1;
    if (e.key === "ArrowRight") to = (at + 1) % ids.length;
    else if (e.key === "ArrowLeft") to = (at - 1 + ids.length) % ids.length;
    else if (e.key === "Home") to = 0;
    else if (e.key === "End") to = ids.length - 1;
    if (to < 0) return;
    e.preventDefault();
    onActivate(ids[to]);
    document.getElementById(`tab-${domId(ids[to])}`)?.focus();
  };

  return (
    <div role="tablist" aria-label={label} className="tablist" onKeyDown={onKeyDown}>
      {tabs.map((t, i) => {
        const selected = active === t.id;
        const dot = t.kind === "chat" && unseen.has(t.id);
        const mark = t.kind === "chat" ? attention[t.key] : undefined;
        const before = tabs.slice(0, i).filter((x) => x.id !== dragging).length;
        const markHere = dropIndex !== null && t.id !== dragging && before === dropIndex;
        return (
          <Fragment key={t.id}>
            {markHere && <DropMarker />}
            <span
              className={selected ? "tab tab-active" : "tab"}
              data-tab-id={t.id}
              data-dragging={dragging === t.id ? "" : undefined}
            >
              <button
                type="button"
                role="tab"
                id={`tab-${domId(t.id)}`}
                className="tab-button"
                aria-controls={`panel-${domId(t.id)}`}
                aria-selected={selected}
                aria-describedby={dot || mark ? `dot-${domId(t.id)}` : undefined}
                tabIndex={selected ? 0 : -1}
                aria-keyshortcuts="Alt+Shift+ArrowLeft Alt+Shift+ArrowRight"
                title={tip(t)}
                onClick={() => onActivate(t.id)}
                onMouseDown={(e) => props.onTabMouseDown?.(t.id, e)}
              >
                {t.kind === "changes" ? <Glyph name="diff" /> : <Icon name={ICON[t.kind]} />}
                <span className="tab-title">{tabTitle(t)}</span>
                {sessionMark(t) && (
                  <>
                    {" "}
                    <span className="tab-session">{sessionMark(t)}</span>
                  </>
                )}
                {mark ? (
                  <AttentionMarker
                    id={`dot-${domId(t.id)}`}
                    state={mark}
                    title={dot ? "New activity" : undefined}
                    hidden
                    compact
                  />
                ) : (
                  dot && (
                    <span
                      id={`dot-${domId(t.id)}`}
                      className="tab-dot"
                      aria-hidden="true"
                      title="New activity"
                    />
                  )
                )}
              </button>
              <button
                type="button"
                className="tab-close icon-button"
                aria-label={closeLabel(t)}
                title={closeLabel(t)}
                onClick={() => onClose(t)}
              >
                <Icon name="close" />
              </button>
            </span>
          </Fragment>
        );
      })}
      {dropIndex !== null && dropIndex >= tabs.filter((t) => t.id !== dragging).length && (
        <DropMarker />
      )}
    </div>
  );
}
