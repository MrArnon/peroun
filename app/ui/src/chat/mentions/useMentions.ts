import { useEffect, useState } from "react";
import { type FileMatch, type FileMatches, workspaceFiles } from "../../api";
import type { MentionToken } from "./mentionToken";

export const MENTION_DEBOUNCE_MS = 60;
const LIMIT = 50;
const NONE: FileMatch[] = [];
// The core's attachment name rule, plus line separators: a mention cannot quote `"`, control
// characters would break the line, and invisible and bidi ones would disguise the name.
const UNSAFE = /["\p{Cc}\u061c\u200b-\u200f\u2028-\u202e\u2060-\u2064\u2066-\u2069\ufeff]/u;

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
        (got) => live && setFound({ ...got, files: got.files.filter((f) => !UNSAFE.test(f.path)) }),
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
