import {
  type KeyboardEvent,
  lazy,
  type ReactNode,
  Suspense,
  useCallback,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { flushSync } from "react-dom";
import { AgentBadge, AgentsContext, agentName, withMarks } from "./agents/AgentBadge";
import {
  type FolderState,
  listSessions,
  onIndexUpdated,
  type SessionRow,
  type SessionSearchHit,
  searchSessions,
  sessionChildren,
} from "./api";
import { draftKeyOf } from "./chat/drafts";
import { folderOf, groupSessions, NO_FOLDER, PINNED, repoLabel } from "./grouping";
import {
  COLLAPSED_KEY,
  EXPANDED_KEY,
  HIDDEN_KEY,
  HIDDEN_SESSIONS_KEY,
  isGroupCollapsed,
  useCollapseByDefault,
  useGroupList,
} from "./groupPrefs";
import { shortcutLabel } from "./keyboard";
import { relativeTime } from "./time";
import { Icon } from "./ui/icons";
import { RowMarks, type RowMarksProps, rowMarkIds, useDraftsChanged } from "./workspace/RowMarks";
import {
  FILTERS,
  FilterButton,
  ListMenuButton,
  readLater,
  useSessionMenu,
} from "./workspace/session-menu/SessionMenuSlot";
import "./workspace/session-menu/session-menu.css";
import { displayName, type SessionFilter, useSessionMarks } from "./workspace/session-menu/marks";

const DEBOUNCE_MS = 150;
const SEARCH_LIMIT = 50;
const LIST_QUERY = { repo: null, limit: 500, offset: 0 };
const FILTER_KEY = "peroun.sessionFilter";
const others = () => import("./workspace/otherFolders");
const OtherFolders = lazy(others);

type Props = {
  onSelect?: (id: string) => void;
  onSelectRow?: (row: SessionRow) => void;
  /** Shown once the history has loaded and turned out empty. */
  empty?: ReactNode;
  /** Live sessions' states by agent session id. */
  liveStates?: Readonly<Record<string, "needsYou" | "running">>;
};

type RowProps = {
  session: SessionRow;
  unread?: boolean;
  /** Set on rows that have the session menu. */
  menuId?: string;
  selected: boolean;
  tabbable: boolean;
  viaChild: boolean;
  hidden?: boolean;
  nested?: boolean;
  /** Shown under the title, with its full path as the tooltip. */
  folder?: string | null;
  onPick: (id: string) => void;
  onFocusRow: (id: string) => void;
};

function SessionOption({
  session,
  unread,
  menuId,
  selected,
  tabbable,
  viaChild,
  hidden,
  nested,
  folder,
  onPick,
  onFocusRow,
}: RowProps) {
  const timeId = `time-${session.id}`;
  const branchId = `branch-${session.id}`;
  const badgeId = `badge-${session.id}`;
  const unreadId = `unread-${session.id}`;
  const agentId = `agent-${session.id}`;
  const folderId = `folder-${session.id}`;
  const { list } = useContext(AgentsContext);
  useDraftsChanged();
  const agent = session.agent && session.agent !== "claude-code" ? session.agent : undefined;
  const shown = displayName(session.id, session.title);
  const name = session.listed || agent ? withMarks(shown) : shown;
  const when = session.updatedMs != null ? relativeTime(session.updatedMs) : "";
  const ownId = session.agentSessionId ?? session.id;
  const marks: RowMarksProps = {
    base: session.id,
    draftKey: draftKeyOf({ agent: session.agent ?? "claude-code", folder: session.cwd, id: ownId }),
    interrupted:
      session.cwd === null
        ? null
        : { agentId: session.agent ?? "claude-code", folder: session.cwd, agentSessionId: ownId },
  };
  const described = [
    unread ? unreadId : "",
    when ? timeId : "",
    session.gitBranch ? branchId : "",
    viaChild ? badgeId : "",
    agent ? agentId : "",
    folder ? folderId : "",
    ...rowMarkIds(marks),
  ]
    .filter(Boolean)
    .join(" ");
  return (
    <div
      role="option"
      aria-label={name}
      aria-selected={selected}
      aria-describedby={described || undefined}
      tabIndex={tabbable ? 0 : -1}
      className={nested ? "session session-nested" : "session"}
      data-session-id={menuId}
      data-agent={agent}
      data-unread={unread || undefined}
      onClick={() => onPick(session.id)}
      onFocus={() => onFocusRow(session.id)}
      onKeyDown={(e) => {
        if (e.key === "Enter") onPick(session.id);
      }}
    >
      {unread ? (
        <span className="session-unread">
          <Icon name="dot" />
          <span id={unreadId} className="visually-hidden">
            Unread
          </span>
        </span>
      ) : null}
      <span className="session-text">
        <span className="session-title">{name}</span>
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
        {folder ? (
          <span id={folderId} className="session-meta" title={folder}>
            {repoLabel(folder)}
          </span>
        ) : null}
      </span>
      {agent ? (
        <span id={agentId}>
          <AgentBadge agentId={agent} name={agentName(list, agent)} />
        </span>
      ) : null}
      <RowMarks {...marks} />
      {hidden ? <span className="badge">Hidden</span> : null}
      {viaChild ? (
        <span id={badgeId} className="badge">
          in subagent
        </span>
      ) : null}
    </div>
  );
}

function GroupMenu({ label, onHide }: { label: string; onHide: () => void }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const item = useRef<HTMLButtonElement>(null);
  const menuId = useId();

  useEffect(() => {
    if (!open) return;
    item.current?.focus();
    const onPointer = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", onPointer);
    return () => document.removeEventListener("pointerdown", onPointer);
  }, [open]);

  return (
    <div className="group-menu" ref={root}>
      <button
        ref={trigger}
        type="button"
        className="group-options"
        aria-label={`Options for ${label}`}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        onClick={() => flushSync(() => setOpen(!open))}
      >
        ⋯
      </button>
      {open ? (
        <div
          id={menuId}
          role="menu"
          aria-label={`Options for ${label}`}
          className="group-menu-list"
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              setOpen(false);
              trigger.current?.focus();
            } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
            } else if (e.key === "Tab") {
              setOpen(false);
            }
          }}
          onBlur={(e) => {
            if (!root.current?.contains(e.relatedTarget as Node | null)) setOpen(false);
          }}
        >
          <button ref={item} type="button" role="menuitem" onClick={onHide}>
            Hide this repository
          </button>
        </div>
      ) : null}
    </div>
  );
}

function storedFilter(): SessionFilter {
  try {
    const v = localStorage.getItem(FILTER_KEY);
    for (const [key] of FILTERS) if (key === v) return key;
  } catch {}
  return "all";
}

function useSessionData() {
  const [rows, setRows] = useState<SessionRow[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [children, setChildren] = useState<Record<string, SessionRow[]>>({});
  const [states, setStates] = useState<ReadonlyMap<string, FolderState>>();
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
        return others().then((m) => m.folderStates(setStates));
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
    states,
    load,
    loaded,
    children,
    toggle,
    isExpanded: (id: string) => expanded.current.has(id),
  };
}

function useSearch(text: string) {
  const [hits, setHits] = useState<SessionSearchHit[] | null>(null);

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

// Keys may hold spaces, which would split an id reference in two.
const idOf = (key: string) => encodeURIComponent(key);

function moveFocus(list: HTMLElement, from: Element, step: 1 | -1) {
  const options = [...list.querySelectorAll<HTMLElement>('[role="option"]')];
  const next = options[options.indexOf(from as HTMLElement) + step];
  next?.focus();
}

export function SessionSidebar({ onSelect, onSelectRow, empty, liveStates }: Props) {
  const { rows, states, load, loaded, children, toggle, isExpanded } = useSessionData();
  const [note, setNote] = useState<string | null>(null);
  const marks = useSessionMarks();
  const menu = useSessionMenu();
  const [filter, setFilter] = useState(storedFilter);
  const [text, setText] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [lastId, setLastId] = useState<string | null>(null);
  const hits = useSearch(text);
  const collapsed = useGroupList(COLLAPSED_KEY);
  const expandedGroups = useGroupList(EXPANDED_KEY);
  const byDefault = useCollapseByDefault();
  const hidden = useGroupList(HIDDEN_KEY);
  const hiddenIds = useGroupList(HIDDEN_SESSIONS_KEY);
  const focusAfterHide = useRef<string | null | undefined>(undefined);
  const searchBox = useRef<HTMLInputElement>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: runs after the hidden list changes
  useEffect(() => {
    if (focusAfterHide.current === undefined) return;
    const target = focusAfterHide.current;
    focusAfterHide.current = undefined;
    const toggles = document.querySelectorAll<HTMLElement>(".group-toggle");
    const next = [...toggles].find((t) => t.dataset.group === target);
    (next ?? searchBox.current)?.focus();
  }, [hidden.list]);

  const pick = (id: string) => {
    readLater(id);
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
    menu.open(e);
    const option = (e.target as Element).closest('[role="option"]');
    if (!option) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      moveFocus(e.currentTarget, option, e.key === "ArrowDown" ? 1 : -1);
    }
  };

  // Stored marks are not checked on load, so only a literal true counts.
  const flag = (id: string, f: "pinned" | "archived" | "unread") => marks[id]?.[f] === true;
  const shows = ({ id }: SessionRow) => {
    const archived = flag(id, "archived");
    if (filter === "archived") return archived;
    if (archived) return false;
    if (filter === "needsYou" || filter === "running") return liveStates?.[id] === filter;
    return filter === "all" || flag(id, filter);
  };
  const chooseFilter = (f: SessionFilter) => {
    setFilter(f);
    try {
      localStorage.setItem(FILTER_KEY, f);
    } catch {}
  };

  const viaChild = new Map(hits?.map((h) => [h.session.id, h.viaChild !== null]));
  // Sessions with no prompt stay out, but another agent's listed rows carry no message count.
  const listed = rows.filter((r) => r.listed || r.userMessages > 0);
  const shown = listed.filter(shows);
  const hid = new Set(hiddenIds.list);
  const visible = shown.filter((r) => !hid.has(r.id));
  const query = text.trim().toLowerCase();
  // Custom names live only here, so the index cannot find them.
  const named = listed.filter((r) => {
    const name = marks[r.id]?.name;
    return (
      !viaChild.has(r.id) &&
      shows(r) &&
      typeof name === "string" &&
      name.toLowerCase().includes(query)
    );
  });
  const groups = hits
    ? [
        ...groupSessions(hits.map((h) => h.session).filter(shows)),
        ...(named.length ? [{ key: "/named", label: "Matching names", sessions: named }] : []),
      ]
    : groupSessions(
        visible,
        new Set(Object.keys(marks).filter((id) => flag(id, "pinned"))),
        states,
      ).filter((g) => !hidden.list.includes(g.key));
  const hideGroup = (key: string) => {
    const keys = groups.map((g) => g.key);
    const at = keys.indexOf(key);
    focusAfterHide.current = keys[at + 1] ?? keys[at - 1] ?? null;
    // An unchanged list never runs the effect, which would leave the target armed.
    if (!hidden.add(key)) focusAfterHide.current = undefined;
  };
  const prefsFor = (key: string) => ({
    collapseByDefault: byDefault && key !== PINNED,
    collapsed: collapsed.list,
    expanded: expandedGroups.list,
    startsCollapsed: key === NO_FOLDER,
  });
  const isCollapsed = (key: string) => !hits && isGroupCollapsed(key, prefsFor(key));
  const toggleGroup = (key: string) => {
    const open = isCollapsed(key);
    if (prefsFor(key).collapseByDefault || key === NO_FOLDER) {
      if (open) expandedGroups.add(key);
      else expandedGroups.remove(key);
    } else if (open) collapsed.remove(key);
    else collapsed.add(key);
  };
  const renderedIds = groups
    .filter((g) => !isCollapsed(g.key))
    .flatMap((g) =>
      g.sessions.flatMap((s) => [s.id, ...(hits ? [] : (children[s.id] ?? []).map((c) => c.id))]),
    );
  const tabbableId = lastId && renderedIds.includes(lastId) ? lastId : renderedIds[0];

  return (
    <nav className="sidebar" aria-label="Session history" data-history>
      <div className="sidebar-search">
        <input
          ref={searchBox}
          type="search"
          aria-label="Search sessions"
          placeholder={`Search sessions (${shortcutLabel("focusSearch")})`}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <FilterButton value={filter} onChange={chooseFilter} />
        <ListMenuButton
          onRefreshing={() => setNote(null)}
          onReport={(line) => {
            setNote(line);
            load();
          }}
        />
      </div>
      {/* Rendered while empty, so its first message is announced. */}
      <p className="sidebar-note sidebar-status" role="status">
        {note}
      </p>
      {loaded && listed.length === 0 && !hits && empty}
      {loaded && groups.length === 0 && (filter !== "all" || (visible.length > 0 && !hits)) ? (
        <p className="sidebar-note">
          {filter === "all"
            ? "All repositories are hidden. Show them in Settings."
            : "No sessions match this filter."}
        </p>
      ) : null}
      <div
        role="listbox"
        aria-label="Sessions"
        tabIndex={-1}
        onKeyDown={onKeyDown}
        onContextMenu={menu.open}
      >
        {groups.map((group) => (
          // biome-ignore lint/a11y/useSemanticElements: a fieldset is not valid inside a listbox
          <div key={group.key} role="group" aria-labelledby={`group-head-${idOf(group.key)}`}>
            <div className={hits ? undefined : "group-head"}>
              <h2 id={`group-head-${idOf(group.key)}`}>
                {hits ? (
                  group.label
                ) : (
                  <button
                    type="button"
                    className="group-toggle"
                    data-group={group.key}
                    aria-controls={`group-body-${idOf(group.key)}`}
                    aria-expanded={!isCollapsed(group.key)}
                    onClick={() => toggleGroup(group.key)}
                  >
                    {group.label}
                  </button>
                )}
              </h2>
              {hits || group.key === PINNED ? null : group.key === NO_FOLDER ? (
                <Suspense>
                  <OtherFolders all={group.sessions} />
                </Suspense>
              ) : (
                <GroupMenu label={group.label} onHide={() => hideGroup(group.key)} />
              )}
            </div>
            <div id={`group-body-${idOf(group.key)}`}>
              {(isCollapsed(group.key) ? [] : group.sessions).map((s) => (
                <div key={s.id}>
                  <SessionOption
                    session={s}
                    unread={flag(s.id, "unread")}
                    menuId={s.id}
                    selected={s.id === selectedId}
                    tabbable={s.id === tabbableId}
                    viaChild={viaChild.get(s.id) ?? false}
                    hidden={!!hits && hidden.list.includes(repoLabel(folderOf(s)))}
                    folder={group.key === NO_FOLDER ? folderOf(s) : undefined}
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
          </div>
        ))}
      </div>
      {hits ? null : (
        <Suspense>
          <OtherFolders hidden={shown.filter((r) => hid.has(r.id))} />
        </Suspense>
      )}
      {menu.slot}
    </nav>
  );
}
