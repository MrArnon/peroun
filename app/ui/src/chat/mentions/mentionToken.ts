import type { FileMatch } from "../../api";

export type MentionToken = { start: number; end: number; query: string };

const SPACE = /\s/;

export function mentionAt(text: string, caret: number): MentionToken | null {
  const start = text.slice(0, caret).lastIndexOf("@");
  if (start < 0 || (start > 0 && !SPACE.test(text[start - 1]))) return null;
  const query = text.slice(start + 1, caret);
  return /[\s@]/.test(query) ? null : { start, end: caret, query };
}

export const mentionPath = (m: FileMatch) => (m.kind === "folder" ? `${m.path}/` : m.path);

export function mentionText(m: FileMatch): string {
  // A leading `~`, `@` or `-` would read as the home folder, a mention or an option.
  const path = /^[~@-]/.test(m.path) ? `./${mentionPath(m)}` : mentionPath(m);
  return SPACE.test(path) ? `@"${path}"` : `@${path}`;
}

export function insertMention(
  text: string,
  token: MentionToken,
  m: FileMatch,
): { text: string; caret: number } {
  const rest = text.slice(token.end);
  const written = mentionText(m);
  return {
    text: text.slice(0, token.start) + written + (SPACE.test(rest[0] ?? "") ? "" : " ") + rest,
    caret: token.start + written.length + 1,
  };
}
