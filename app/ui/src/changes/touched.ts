import type { ChatItem } from "../chat/reducer";

export function touchedFiles(
  _items: ChatItem[],
  _cwd: string,
): { inside: string[]; outside: string[] } {
  return { inside: [], outside: [] };
}
