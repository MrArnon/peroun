import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import {
  listSessions,
  onIndexUpdated,
  type SearchHit,
  type SessionRow,
  searchSessions,
  sessionChildren,
} from "./api";
import { groupSessions } from "./grouping";

const DEBOUNCE_MS = 150;
const SEARCH_LIMIT = 50;
const LIST_QUERY = { repo: null, limit: 500, offset: 0 };

type Props = { onSelect: (id: string) => void };

type RowProps = {
  session: SessionRow;
  selected: boolean;
  tabbable: boolean;
  viaChild: boolean;
  nested?: boolean;
  onPick: (id: string) => void;
};

function SessionOption({ session, selected, tabbable, viaChild, nested, onPick }: RowProps) {
  return (
    <div
      role="option"
      aria-label={session.title}
      aria-selected={selected}
      tabIndex={tabbable ? 0 : -1}
      className={nested ? "session session-nested" : "session"}
      onClick={() => onPick(session.id)}
      onKeyDown={(e) => {
        if (e.key === "Enter") onPick(session.id);
      }}
    >
      <span className="session-title">{session.title}</span>
      {session.gitBranch ? <span className="session-branch">{session.gitBranch}</span> : null}
      {viaChild ? <span className="badge">in subagent</span> : null}
    </div>
  );
}

function useSessionData() {
  const [rows, setRows] = useState<SessionRow[]>([]);
  const [children, setChildren] = useState<Record<string, SessionRow[]>>({});
  const expanded = useRef(new Set<string>());

  const load = useCallback(() => {
    listSessions(LIST_QUERY)
      .then(setRows)
      .catch(() => {});
    for (const id of expanded.current) {
      sessionChildren(id)
        .then((kids) => setChildren((c) => ({ ...c, [id]: kids })))
        .catch(() => {});
    }
  }, []);

  useEffect(() => {
    load();
    return onIndexUpdated(load);
  }, [load]);

  const toggle = (id: string) => {
    if (expanded.current.delete(id)) {
      setChildren(({ [id]: _, ...rest }) => rest);
      return;
    }
    expanded.current.add(id);
    sessionChildren(id)
      .then((kids) => setChildren((c) => ({ ...c, [id]: kids })))
      .catch(() => {});
  };

  return { rows, children, toggle };
}

function useSearch(text: string) {
  const [hits, setHits] = useState<SearchHit[] | null>(null);

  useEffect(() => {
    if (text.trim() === "") {
      setHits(null);
      return;
    }
    let stale = false;
    const timer = setTimeout(() => {
      searchSessions(text, SEARCH_LIMIT)
        .then((h) => !stale && setHits(h))
        .catch(() => {});
    }, DEBOUNCE_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [text]);

  return hits;
}

function moveFocus(list: HTMLElement, from: Element, step: 1 | -1) {
  const options = [...list.querySelectorAll<HTMLElement>('[role="option"]')];
  const next = options[options.indexOf(from as HTMLElement) + step];
  next?.focus();
}

export function SessionSidebar({ onSelect }: Props) {
  const { rows, children, toggle } = useSessionData();
  const [text, setText] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const hits = useSearch(text);

  const pick = (id: string) => {
    setSelectedId(id);
    onSelect(id);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const option = (e.target as Element).closest('[role="option"]');
    if (!option) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      moveFocus(e.currentTarget, option, e.key === "ArrowDown" ? 1 : -1);
    }
  };

  const viaChild = new Map(hits?.map((h) => [h.session.id, h.viaChild !== null]));
  const groups = groupSessions(hits ? hits.map((h) => h.session) : rows);
  const firstId = groups[0]?.sessions[0]?.id;
  const tabbableId = selectedId ?? firstId;

  return (
    <nav className="sidebar" aria-label="Session history">
      <input
        type="search"
        aria-label="Search sessions"
        placeholder="Search sessions"
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      <div role="listbox" aria-label="Sessions" tabIndex={-1} onKeyDown={onKeyDown}>
        {groups.map((group) => (
          <section key={group.label} aria-label={group.label}>
            <h2>{group.label}</h2>
            {group.sessions.map((s) => (
              <div key={s.id}>
                <SessionOption
                  session={s}
                  selected={s.id === selectedId}
                  tabbable={s.id === tabbableId}
                  viaChild={viaChild.get(s.id) ?? false}
                  onPick={pick}
                />
                {!hits && s.childCount > 0 ? (
                  <button type="button" className="subagents" onClick={() => toggle(s.id)}>
                    {s.childCount} {s.childCount === 1 ? "subagent" : "subagents"}
                  </button>
                ) : null}
                {!hits &&
                  children[s.id]?.map((c) => (
                    <SessionOption
                      key={c.id}
                      session={c}
                      selected={c.id === selectedId}
                      tabbable={false}
                      viaChild={false}
                      nested
                      onPick={pick}
                    />
                  ))}
              </div>
            ))}
          </section>
        ))}
      </div>
    </nav>
  );
}
