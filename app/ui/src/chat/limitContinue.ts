import { setContinues } from "../workspace/continuesList";
import { boxes, subscribeDrafts } from "./drafts";

type Send = (text: string) => void;
type Entry = {
  at: number;
  text: string;
  /** The box's own text, put back on cancel. */
  back: string;
  limit: string;
  moved: boolean;
  timer: ReturnType<typeof setTimeout>;
};

export const CONTINUE_TEXT = "Continue.";
const RESET_MARGIN_MS = 60_000;
// A view remounted elsewhere registers again within this time, so only a closed tab loses it.
const CLOSE_GRACE_MS = 1_000;

const senders = new Map<string, Send>();
const entries = new Map<string, Entry>();
const listeners = new Set<() => void>();

function changed(): void {
  setContinues(
    [...entries].map(([key, e]) => ({ key, name: "", kind: "chat", state: "continue", at: e.at })),
  );
  for (const fn of listeners) fn();
}

const timerFor = (key: string, at: number) =>
  setTimeout(() => fire(key), Math.min(Math.max(0, at - Date.now()), 2 ** 31 - 1));

function fire(key: string): void {
  const e = entries.get(key);
  if (!e) return;
  if (e.at > Date.now()) {
    e.timer = timerFor(key, e.at);
    return;
  }
  entries.delete(key);
  changed();
  senders.get(key)?.(e.text);
}

/** Lets a continue at a plan limit's reset go through the chat's own send path. */
export function registerSender(key: string, send: Send): () => void {
  senders.set(key, send);
  return () => {
    if (senders.get(key) !== send) return;
    senders.delete(key);
    setTimeout(() => {
      if (!senders.has(key)) cancelContinue(key);
    }, CLOSE_GRACE_MS);
  };
}

/** When a continue goes for a limit resetting at `resetsAt` (seconds). */
export const continueAt = (resetsAt: number) => resetsAt * 1000 + RESET_MARGIN_MS;

export function scheduleContinue(key: string, at: number, back: string, limit: string): void {
  const old = entries.get(key);
  if (old) clearTimeout(old.timer);
  const text = back.trim() ? back : CONTINUE_TEXT;
  entries.set(key, { at, text, back, limit, moved: false, timer: timerFor(key, at) });
  changed();
}

/** Moves a continue to a new reset of its limit once; later moves are ignored. */
export function moveContinue(key: string, at: number, limit: string): void {
  const e = entries.get(key);
  if (!e || e.moved || e.limit !== limit || e.at === at) return;
  e.at = at;
  e.moved = true;
  clearTimeout(e.timer);
  e.timer = timerFor(key, at);
  changed();
}

/** Drops the continue and answers the box's text it took. */
export function cancelContinue(key: string): string | null {
  const e = entries.get(key);
  if (!e) return null;
  clearTimeout(e.timer);
  entries.delete(key);
  changed();
  return e.back;
}

/** Drops the continue and puts its text back in the message box. */
export function cancelToBox(key: string): void {
  const back = cancelContinue(key);
  const box = boxes.get(key);
  if (back && box) box.set(box.get() ? `${box.get()}\n\n${back}` : back);
}

// The session ended: its continue goes, and the text comes back to the box.
subscribeDrafts(() => {
  for (const key of [...entries.keys()]) if (boxes.get(key)?.off) cancelToBox(key);
});

export const continueOf = (key: string): number | null => entries.get(key)?.at ?? null;

export function subscribeContinue(fn: () => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}
