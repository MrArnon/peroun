import { NOTICES_MAX } from "../../releaseLimits";
import type { Attention } from "../attention";

// plain: the title is the whole sentence, so no state word follows it.
export type NoticeAsk = { sessionKey: string; title: string; state: Attention; plain?: boolean };
export type ShownAsk = NoticeAsk & { seq: number };

let listener: ((n: NoticeAsk) => void) | null = null;
const waiting: NoticeAsk[] = [];

export function raiseNotice(n: NoticeAsk): void {
  if (listener) {
    listener(n);
    return;
  }
  waiting.push(n);
  if (waiting.length > NOTICES_MAX) waiting.splice(0, waiting.length - NOTICES_MAX);
}

export function onNoticeAsked(cb: (n: NoticeAsk) => void): () => void {
  listener = cb;
  for (const n of waiting.splice(0)) cb(n);
  return () => {
    if (listener === cb) listener = null;
  };
}
