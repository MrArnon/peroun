import { listSessions } from "../api";
import { draftKeyOf } from "./drafts";

const LIST = 500;

/** Drops the drafts among `known` whose session the list no longer holds; a full page may leave some out. */
export function prune(known: string[], drop: (key: string) => void): Promise<void> {
  return listSessions({ repo: null, limit: LIST, offset: 0 }).then(
    (rows) => {
      if (!rows.length || rows.length >= LIST) return;
      const listed = new Set(
        rows.map((r) =>
          draftKeyOf({
            agent: r.agent ?? "claude-code",
            folder: r.cwd,
            id: r.agentSessionId ?? r.id,
          }),
        ),
      );
      for (const key of known) if (!listed.has(key)) drop(key);
    },
    () => {},
  );
}
