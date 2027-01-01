import { useContext, useEffect, useState } from "react";
import { AgentBadge, AgentsContext, agentName } from "../agents/AgentBadge";
import type { LiveSession } from "../api";
import { draftKeyOf } from "../chat/drafts";
import { Icon } from "../ui/icons";
import { AttentionMarker } from "./AttentionMarker";
import { ATTENTION_LABEL, type Attention } from "./attention";
import { RowMarks, type RowMarksProps, rowMarkIds, useDraftsChanged } from "./RowMarks";
import { displayName, useSessionMarks } from "./session-menu/marks";
import { useSessionMenu } from "./session-menu/SessionMenuSlot";
import { lastSegment, liveRemoval, onLiveRemovalChange, STATUS_LABEL } from "./store";

type Props = {
  sessions: LiveSession[];
  attention: Readonly<Record<string, Attention>>;
  onOpen: (key: string) => void;
  onDismiss: (key: string) => void;
  onClearClosed: () => void;
  onRestart?: (key: string) => void;
};

export function useClosedRemoval(
  sessions: LiveSession[],
  attention: Readonly<Record<string, Attention>>,
  remove: (keys: string[]) => void,
) {
  const [setting, setSetting] = useState(liveRemoval);
  useEffect(() => onLiveRemovalChange(() => setSetting(liveRemoval())), []);
  const [since] = useState(() => new Map<string, number>());
  const expired = sessions.filter((s) => s.state === "closed" && attention[s.key] !== "failed");
  const keys = expired.map((s) => s.key).join("\n");
  useEffect(() => {
    const now = Date.now();
    const present = new Set(keys.split("\n"));
    for (const k of since.keys()) if (!present.has(k)) since.delete(k);
    for (const k of present) if (k && !since.has(k)) since.set(k, now);
    if (setting === "never" || since.size === 0) return;
    const ms = Number(setting) * 60_000;
    const wait = Math.max(0, Math.min(...since.values()) + ms - Date.now());
    const timer = setTimeout(() => {
      const cutoff = Date.now() - ms;
      remove([...since].filter(([, t]) => t <= cutoff).map(([k]) => k));
    }, wait);
    return () => clearTimeout(timer);
  }, [keys, setting, since, remove]);
}

export function LiveSessions(props: Props) {
  const { sessions, attention, onOpen, onDismiss, onClearClosed, onRestart } = props;
  useSessionMarks();
  useDraftsChanged();
  const menu = useSessionMenu(onRestart);
  const { list } = useContext(AgentsContext);
  return (
    <section
      className="live"
      aria-label="Live sessions"
      onContextMenu={menu.open}
      onKeyDown={menu.open}
    >
      <div className="live-heading">
        <h2>Live</h2>
        {sessions.some((s) => s.state === "closed") && (
          <button type="button" className="live-clear" onClick={onClearClosed}>
            Clear closed
          </button>
        )}
      </div>
      {sessions.length === 0 && <p className="live-empty">No live sessions</p>}
      {sessions.map((s) => {
        const title = displayName(s.agentSessionId, lastSegment(s.cwd));
        const mark = attention[s.key];
        const titleId = `live-title-${s.key.replace(/[^A-Za-z0-9-]/g, (c) => `_${c.charCodeAt(0).toString(16)}_`)}`;
        const markId = `live-mark-${s.key}`;
        const status = STATUS_LABEL[s.state];
        // The label already says the state; a marker with the same word would repeat it.
        const describe = mark && ATTENTION_LABEL[mark] !== status;
        const marks: RowMarksProps = {
          base: titleId,
          draftKey: draftKeyOf({
            agent: s.agentId ?? "claude-code",
            folder: s.cwd,
            id: s.agentSessionId ?? s.resumeId,
            liveKey: s.key,
          }),
        };
        const described = [describe ? markId : "", ...rowMarkIds(marks)].filter(Boolean).join(" ");
        return (
          <div key={s.key} className="live-item">
            <button
              type="button"
              className="live-row"
              aria-label={`${title} — ${status}`}
              aria-describedby={described || undefined}
              data-session-id={s.agentSessionId ?? undefined}
              onClick={() => onOpen(s.key)}
            >
              <span className={`status-dot status-${s.state}`} aria-hidden="true" />
              <span id={titleId} className="live-title">
                {title}
              </span>
              {s.agentId && <AgentBadge agentId={s.agentId} name={agentName(list, s.agentId)} />}
              {mark ? (
                <AttentionMarker id={markId} state={mark} />
              ) : (
                <span className="live-state">{status}</span>
              )}
              <RowMarks {...marks} />
            </button>
            <button
              type="button"
              className="icon-button"
              aria-label="Remove from Live"
              title="Remove from Live"
              aria-describedby={titleId}
              onClick={() => onDismiss(s.key)}
            >
              <Icon name="close" />
            </button>
          </div>
        );
      })}
      {menu.slot}
    </section>
  );
}
