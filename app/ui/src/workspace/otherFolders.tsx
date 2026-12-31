// The hide and show part of the session list and the folders' states; nothing here deletes.
import { useEffect, useRef, useState } from "react";
import type { FolderState, SessionRow } from "../api";
import { folderOf, NO_FOLDER, OTHER_FOLDERS } from "../grouping";
import { HIDDEN_SESSIONS_KEY } from "../groupPrefs";
import { displayName, sessionMarks } from "./session-menu/marks";
import { sessionFoldersState } from "./sessionFoldersApi";

export const HIDDEN_OTHER_FOLDERS_KEY = "peroun.hiddenOtherFolders";
// groupPrefs' EXPANDED_KEY, spelled here so the first chunk exports nothing new for it.
const EXPANDED_KEY = "peroun.expandedGroups";
// HIDDEN_SESSIONS_MAX; the tests mock its module with the state call alone.
const HIDDEN_MAX = 5_000;
// The hidden row whose button takes the focus once the list has changed; "" for the toggle.
let refocus: string | undefined;
// Set by "Show all" with its list: the group's heading takes the focus once it is drawn.
let toGroup: { nav?: Element | null } | undefined;
// The states the list last had, so the hidden part groups its rows alike.
let states: ReadonlyMap<string, FolderState> | undefined;

function read(key: string): string[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

const stored = () => read(HIDDEN_SESSIONS_KEY);
let keptRaw: string | null | undefined;
let keptSet = new Set<string>();
// Parsed again only when the stored text changes, not on every draw of the hidden part.
function keptIds(): ReadonlySet<string> {
  let raw: string | null = null;
  try {
    raw = localStorage.getItem(HIDDEN_OTHER_FOLDERS_KEY);
  } catch {}
  if (raw !== keptRaw) {
    keptRaw = raw;
    keptSet = new Set(read(HIDDEN_OTHER_FOLDERS_KEY));
  }
  return keptSet;
}
const merged = (into: string[], ids: readonly string[]) => [
  ...into.filter((id) => !ids.includes(id)),
  ...ids,
];

function write(key: string, ids: string[]) {
  if (ids.length) localStorage.setItem(key, JSON.stringify(ids.slice(-HIDDEN_MAX)));
  else localStorage.removeItem(key);
}

// The kept ids follow only a stored hidden list; false when that write is refused.
function store(ids: string[], kept?: string[], collapse?: boolean): boolean {
  try {
    write(HIDDEN_SESSIONS_KEY, ids);
  } catch {
    refocus = undefined;
    return false;
  }
  try {
    if (kept) write(HIDDEN_OTHER_FOLDERS_KEY, kept);
    // The group comes back collapsed, as it starts.
    if (collapse)
      write(
        EXPANDED_KEY,
        read(EXPANDED_KEY).filter((k) => k !== NO_FOLDER),
      );
  } catch {}
  // The list reads its storage again on this event, as it does for another window's change.
  dispatchEvent(new StorageEvent("storage", { key: HIDDEN_SESSIONS_KEY }));
  return true;
}

/** Hides `ids`; `group` keeps them as the Other folders group's too. */
export function hideSessions(ids: readonly string[], group?: boolean) {
  return store(
    merged(stored(), ids),
    group ? merged(read(HIDDEN_OTHER_FOLDERS_KEY), ids) : undefined,
  );
}

/** Shows every kept id and `ids` again, in one write of each list; false when refused. */
export function showOtherFolders(ids: readonly string[] = []): boolean {
  const back = new Set([...read(HIDDEN_OTHER_FOLDERS_KEY), ...ids]);
  return store(
    stored().filter((id) => !back.has(id)),
    [],
    true,
  );
}

const showSession = (id: string) => store(stored().filter((h) => h !== id));

/** Hands on the folders' states; nothing when the core cannot answer. */
export function folderStates(set: (states?: ReadonlyMap<string, FolderState>) => void) {
  return sessionFoldersState().then(
    (s) => {
      states = s instanceof Object ? new Map(Object.entries(s)) : undefined;
      set(states);
    },
    () => {},
  );
}

/** "Hide all" for `all`, else the hidden sessions of the list, each shown again on request. */
export default function OtherFolders({
  hidden = [],
  all,
}: {
  hidden?: readonly SessionRow[];
  all?: readonly SessionRow[];
}) {
  const [open, setOpen] = useState(false);
  const [refused, setRefused] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (toGroup) {
      const { nav } = toGroup;
      toGroup = undefined;
      // A hidden group is not drawn: the list, or its search box, takes the focus.
      (
        document.querySelector<HTMLElement>(`.group-toggle[data-group="${NO_FOLDER}"]`) ??
        box.current?.querySelector<HTMLElement>("button[aria-expanded]") ??
        nav?.querySelector<HTMLElement>('[role="option"][tabindex="0"]') ??
        nav?.querySelector<HTMLElement>('input[type="search"]')
      )?.focus();
      return;
    }
    const at = refocus;
    if (at === undefined || !box.current) return;
    refocus = undefined;
    const rows = [...box.current.querySelectorAll<HTMLElement>("[data-id]")];
    (
      rows.find((b) => b.dataset.id === at) ?? box.current.querySelector("button[aria-expanded]")
    )?.focus();
  });
  if (all)
    return (
      <button
        type="button"
        className="group-options"
        aria-description={`Hides every session in ${OTHER_FOLDERS}`}
        onClick={() => {
          refocus = "";
          hideSessions(
            all.map((s) => s.id),
            true,
          );
        }}
      >
        Hide all
      </button>
    );
  // As grouping.ts draws the group: a folder whose state is known gets a group of its own.
  // A pinned session returns to Pinned, as grouping.ts' first rule says.
  const kept = keptIds();
  const mine = hidden.filter(
    (s) =>
      kept.has(s.id) ||
      (states && !sessionMarks(s.id)?.pinned && states.get(folderOf(s) ?? "") !== "known"),
  );
  // A refusal goes with its line, so a later hide draws the line without it.
  if (refused && !mine.length) setRefused(false);
  if (!hidden.length) return null;
  return (
    <div className="hidden-sessions" ref={box}>
      {mine.length ? (
        <div>
          {OTHER_FOLDERS}: {mine.length} hidden{" "}
          <button
            type="button"
            aria-label={`Show all sessions of ${OTHER_FOLDERS}`}
            onClick={() => {
              const nav = box.current?.closest("nav");
              const done = showOtherFolders(mine.map((s) => s.id));
              setRefused(!done);
              if (done) toGroup = { nav };
            }}
          >
            Show all
          </button>
          {refused ? <p role="alert">Peroun could not save this change.</p> : null}
        </div>
      ) : null}
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
        Show hidden sessions ({hidden.length})
      </button>
      {open ? (
        <ul aria-label="Hidden sessions">
          {hidden.map((s, i) => {
            const name = displayName(s.id, s.title);
            return (
              <li key={s.id}>
                <span title={folderOf(s) ?? undefined}>{name}</span>
                <button
                  type="button"
                  data-id={s.id}
                  aria-label={`Show in the list: ${name}`}
                  onClick={() => {
                    const nav = box.current?.closest("nav");
                    refocus = (hidden[i + 1] ?? hidden[i - 1])?.id;
                    showSession(s.id);
                    // The hidden list is gone: the session list, or its search box, takes focus.
                    if (refocus === undefined)
                      setTimeout(() =>
                        (
                          nav?.querySelector<HTMLElement>('[role="option"][tabindex="0"]') ??
                          nav?.querySelector<HTMLElement>('input[type="search"]')
                        )?.focus(),
                      );
                  }}
                >
                  Show in the list
                </button>
              </li>
            );
          })}
        </ul>
      ) : null}
    </div>
  );
}
