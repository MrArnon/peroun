import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import {
  listSessions,
  onIndexUpdated,
  type SearchHit,
  type SessionRow,
  searchSessions,
  sessionChildren,
} from "./api";
import { groupSessions } from "./grouping";
import { shortcutLabel } from "./keyboard";
import { relativeTime } from "./time";

const DEBOUNCE_MS = 150;
const SEARCH_LIMIT = 50;
const LIST_QUERY = { repo: null, limit: 500, offset: 0 };

type Props = {
  onSelect?: (id: string) => void;
  onSelectRow?: (row: SessionRow) => void;
  /** Shown once the history has loaded and turned out empty. */
  empty?: ReactNode;
};

type RowProps = {
  session: SessionRow;
  selected: boolean;
  tabbable: boolean;
  viaChild: boolean;
  nested?: boolean;
  onPick: (id: string) => void;
  onFocusRow: (id: string) => void;
};

function SessionOption({
  session,
  selected,
  tabbable,
  viaChild,
  nested,
  onPick,
  onFocusRow,
}: RowProps) {
  const timeId = `time-${session.id}`;
  const branchId = `branch-${session.id}`;
  const badgeId = `badge-${session.id}`;
  const when = session.updatedMs != null ? relativeTime(session.updatedMs) : "";
  const described = [when ? timeId : "", session.gitBranch ? branchId : "", viaChild ? badgeId : ""]
    .filter(Boolean)
    .join(" ");
  return (
    <div
      role="option"
      aria-label={session.title}
      aria-selected={selected}
      aria-describedby={described || undefined}
      tabIndex={tabbable ? 0 : -1}
      className={nested ? "session session-nested" : "session"}
      onClick={() => onPick(session.id)}
      onFocus={() => onFocusRow(session.id)}
      onKeyDown={(e) => {
        if (e.key === "Enter") onPick(session.id);
      }}
    >
      <span className="session-text">
        <span className="session-title">{session.title}</span>
        {when || session.gitBranch ? (
          <span className="session-meta">
            {when ? <span id={timeId}>{when}</span> : null}
            {when && session.gitBranch ? " · " : null}
            {session.gitBranch ? (
              <span id={branchId} className="session-branch">
                {session.gitBranch}
              </span>
            ) : null}
          </span>
        ) : null}
      </span>
      {viaChild ? (
        <span id={badgeId} className="badge">
          in subagent
        </span>
      ) : null}
    </div>
  );
}

function useSessionData() {
  const [rows, setRows] = useState<SessionRow[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [children, setChildren] = useState<Record<string, SessionRow[]>>({});
  const expanded = useRef(new Set<string>());

  const loadChildren = useCallback((id: string) => {
    sessionChildren(id)
      .then((kids) => {
        if (expanded.current.has(id)) setChildren((c) => ({ ...c, [id]: kids }));
      })
      .catch(() => {});
  }, []);

  const load = useCallback(() => {
    listSessions(LIST_QUERY)
      .then((r) => {
        setRows(r);
        setLoaded(true);
      })
      .catch(() => {});
    for (const id of expanded.current) loadChildren(id);
  }, [loadChildren]);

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
    loadChildren(id);
  };

  return {
    rows,
    loaded,
    children,
    toggle,
    isExpanded: (id: string) => expanded.current.has(id),
  };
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

export function SessionSidebar({ onSelect, onSelectRow, empty }: Props) {
  const { rows, loaded, children, toggle, isExpanded } = useSessionData();
  const [text, setText] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [lastId, setLastId] = useState<string | null>(null);
  const hits = useSearch(text);

  const pick = (id: string) => {
    setSelectedId(id);
    setLastId(id);
    onSelect?.(id);
    const row =
      rows.find((r) => r.id === id) ??
      hits?.find((h) => h.session.id === id)?.session ??
      Object.values(children)
        .flat()
        .find((c) => c.id === id);
    if (row) onSelectRow?.(row);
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
  const renderedIds = groups.flatMap((g) =>
    g.sessions.flatMap((s) => [s.id, ...(hits ? [] : (children[s.id] ?? []).map((c) => c.id))]),
  );
  const tabbableId = lastId && renderedIds.includes(lastId) ? lastId : renderedIds[0];

  return (
    <nav className="sidebar" aria-label="Session history">
      <input
        type="search"
        aria-label="Search sessions"
        placeholder={`Search sessions (${shortcutLabel("focusSearch")})`}
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      {loaded && rows.length === 0 && !hits && empty}
      <div role="listbox" aria-label="Sessions" tabIndex={-1} onKeyDown={onKeyDown}>
        {groups.map((group) => (
          // biome-ignore lint/a11y/useSemanticElements: a fieldset is not valid inside a listbox
          <div key={group.label} role="group" aria-labelledby={`group-${group.label}`}>
            <h2 id={`group-${group.label}`}>{group.label}</h2>
            {group.sessions.map((s) => (
              <div key={s.id}>
                <SessionOption
                  session={s}
                  selected={s.id === selectedId}
                  tabbable={s.id === tabbableId}
                  viaChild={viaChild.get(s.id) ?? false}
                  onPick={pick}
                  onFocusRow={setLastId}
                />
                {!hits && s.childCount > 0 ? (
                  <button
                    type="button"
                    className="subagents"
                    aria-expanded={isExpanded(s.id)}
                    aria-controls={`children-${s.id}`}
                    onClick={() => toggle(s.id)}
                  >
                    {s.childCount} {s.childCount === 1 ? "subagent" : "subagents"}
                  </button>
                ) : null}
                {!hits && children[s.id] ? (
                  // biome-ignore lint/a11y/useSemanticElements: a fieldset is not valid inside a listbox
                  <div id={`children-${s.id}`} role="group" aria-label="Subagents">
                    {children[s.id].map((c) => (
                      <SessionOption
                        key={c.id}
                        session={c}
                        selected={c.id === selectedId}
                        tabbable={c.id === tabbableId}
                        viaChild={false}
                        nested
                        onPick={pick}
                        onFocusRow={setLastId}
                      />
                    ))}
                  </div>
                ) : null}
              </div>
            ))}
          </div>
        ))}
      </div>
    </nav>
  );
}
