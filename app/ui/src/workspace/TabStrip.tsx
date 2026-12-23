import type { KeyboardEvent } from "react";
import { Icon, type IconName } from "../ui/icons";
import { AttentionMarker } from "./AttentionMarker";
import type { Attention } from "./attention";
import type { Tab } from "./store";

const ICON: Record<Tab["kind"], IconName> = {
  start: "sessions",
  transcript: "transcript",
  chat: "chat",
  terminal: "terminal",
};

export function tabTitle(t: Tab): string {
  if (t.kind === "chat" || t.kind === "transcript") return t.title;
  if (t.kind === "terminal") return "Terminal";
  return "Start";
}

const closeLabel = (t: Tab) =>
  `Close ${t.kind === "terminal" ? `Terminal ${t.sessionId.slice(0, 8)}` : tabTitle(t)}`;

type Props = {
  label: string;
  tabs: Tab[];
  active: string | null;
  unseen: ReadonlySet<string>;
  attention: Readonly<Record<string, Attention>>;
  onActivate: (tabId: string) => void;
  onClose: (tab: Tab) => void;
};

export function TabStrip({ label, tabs, active, unseen, attention, onActivate, onClose }: Props) {
  const onKeyDown = (e: KeyboardEvent<HTMLElement>) => {
    if ((e.target as HTMLElement).getAttribute("role") !== "tab") return;
    const ids = tabs.map((t) => t.id);
    const at = active ? ids.indexOf(active) : -1;
    let to = -1;
    if (e.key === "ArrowRight") to = (at + 1) % ids.length;
    else if (e.key === "ArrowLeft") to = (at - 1 + ids.length) % ids.length;
    else if (e.key === "Home") to = 0;
    else if (e.key === "End") to = ids.length - 1;
    if (to < 0) return;
    e.preventDefault();
    onActivate(ids[to]);
    document.getElementById(`tab-${ids[to]}`)?.focus();
  };

  return (
    <div role="tablist" aria-label={label} className="tablist" onKeyDown={onKeyDown}>
      {tabs.map((t) => {
        const selected = active === t.id;
        const dot = t.kind === "chat" && unseen.has(t.id);
        const mark = t.kind === "chat" ? attention[t.key] : undefined;
        return (
          <span key={t.id} className={selected ? "tab tab-active" : "tab"}>
            <button
              type="button"
              role="tab"
              id={`tab-${t.id}`}
              className="tab-button"
              aria-controls={`panel-${t.id}`}
              aria-selected={selected}
              aria-describedby={dot || mark ? `dot-${t.id}` : undefined}
              tabIndex={selected ? 0 : -1}
              title={t.kind === "chat" ? t.cwd : undefined}
              onClick={() => onActivate(t.id)}
            >
              <Icon name={ICON[t.kind]} />
              <span className="tab-title">{tabTitle(t)}</span>
              {t.kind === "terminal" && (
                <>
                  {" "}
                  <span className="tab-session">{t.sessionId.slice(0, 8)}</span>
                </>
              )}
              {mark ? (
                <AttentionMarker
                  id={`dot-${t.id}`}
                  state={mark}
                  title={dot ? "New activity" : undefined}
                  hidden
                  compact
                />
              ) : (
                dot && (
                  <span
                    id={`dot-${t.id}`}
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
        );
      })}
    </div>
  );
}
