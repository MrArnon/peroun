import { useEffect, useState } from "react";
import { type FileMatch, type FileMatches, workspaceFiles } from "../../api";
import type { MentionToken } from "./mentionToken";

export const MENTION_DEBOUNCE_MS = 60;
const LIMIT = 50;
const NONE: FileMatch[] = [];

export function useMentions(
  cwd: string | undefined,
  token: MentionToken | null,
): { matches: FileMatch[]; truncated: boolean } {
  const [found, setFound] = useState<FileMatches | null>(null);
  const query = token ? token.query : null;

  useEffect(() => {
    if (!cwd || query === null) {
      setFound(null);
      return;
    }
    let live = true;
    const timer = setTimeout(() => {
      workspaceFiles(cwd, query, LIMIT).then(
        (got) => live && setFound(got),
        () => live && setFound(null),
      );
    }, MENTION_DEBOUNCE_MS);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [cwd, query]);

  return { matches: found?.files ?? NONE, truncated: found?.truncated ?? false };
}
