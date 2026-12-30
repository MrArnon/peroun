// The hide and show part of the session list and the folders' states; nothing here deletes.
import { useEffect, useRef, useState } from "react";
import type { FolderState, SessionRow } from "../api";
import { folderOf, OTHER_FOLDERS } from "../grouping";
import { HIDDEN_SESSIONS_KEY } from "../groupPrefs";
import { displayName } from "./session-menu/marks";
import { sessionFoldersState } from "./sessionFoldersApi";

// HIDDEN_SESSIONS_MAX; the tests mock its module with the state call alone.
const HIDDEN_MAX = 5_000;
// The hidden row whose button takes the focus once the list has changed; "" for the toggle.
let refocus: string | undefined;

function stored(): string[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(HIDDEN_SESSIONS_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

function store(ids: string[]) {
  try {
    if (ids.length)
      localStorage.setItem(HIDDEN_SESSIONS_KEY, JSON.stringify(ids.slice(-HIDDEN_MAX)));
    else localStorage.removeItem(HIDDEN_SESSIONS_KEY);
  } catch {
    refocus = undefined;
    return;
  }
  // The list reads its storage again on this event, as it does for another window's change.
  dispatchEvent(new StorageEvent("storage", { key: HIDDEN_SESSIONS_KEY }));
}

export function hideSessions(ids: readonly string[]) {
  store([...stored().filter((id) => !ids.includes(id)), ...ids]);
}

const showSession = (id: string) => store(stored().filter((h) => h !== id));

/** Hands on the folders' states; nothing when the core cannot answer. */
export function folderStates(set: (states?: ReadonlyMap<string, FolderState>) => void) {
  return sessionFoldersState().then(
    (s) => set(s instanceof Object ? new Map(Object.entries(s)) : undefined),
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
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const at = refocus;
    if (at === undefined || !box.current) return;
    refocus = undefined;
    const rows = [...box.current.querySelectorAll<HTMLElement>("[data-id]")];
    (rows.find((b) => b.dataset.id === at) ?? box.current.querySelector("button"))?.focus();
  });
  if (all)
    return (
      <button
        type="button"
        className="group-options"
        aria-description={`Hides every session in ${OTHER_FOLDERS}`}
        onClick={() => {
          refocus = "";
          hideSessions(all.map((s) => s.id));
        }}
      >
        Hide all
      </button>
    );
  if (!hidden.length) return null;
  return (
    <div className="hidden-sessions" ref={box}>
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
