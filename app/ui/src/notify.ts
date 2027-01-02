import { type NotifyFailure, type NotifyKind, type NotifyOutcome, notifySend } from "./api";
import { TEST_NOTIFY_DELAY_S } from "./releaseLimits";
import { windowIsFocused, windowSetBadge } from "./ui/windowCalls";
import { type Attention, notificationsEnabled, notifyInFront } from "./workspace/attention";
import { raiseNotice } from "./workspace/toast/signal";

export type NotifyProblem =
  | { at: number; outcome: "blocked" }
  | { at: number; outcome: "failed"; reason: NotifyFailure | "unavailable" };
export type TestResult = NotifyOutcome | { outcome: "failed"; reason: "unavailable" };

export const REASON_TEXT: Record<NotifyFailure | "unavailable", string> = {
  noService: "no notification service is running",
  refused: "the system refused it",
  timedOut: "the system did not answer in time",
  unavailable: "Peroun could not reach the system's notifications",
};

const UNAVAILABLE = { outcome: "failed", reason: "unavailable" } as const;

let problem: NotifyProblem | null = null;
const listeners = new Set<(p: NotifyProblem | null) => void>();

function record(answer: TestResult): void {
  const at = Date.now();
  const next: NotifyProblem | null =
    answer.outcome === "sent"
      ? null
      : answer.outcome === "blocked"
        ? { at, outcome: "blocked" }
        : { at, outcome: "failed", reason: answer.reason };
  if (next === null && problem === null) return;
  problem = next;
  for (const listener of listeners) listener(next);
}

export type Sounds = Record<Exclude<NotifyKind, "test">, boolean>;
export const SOUNDS_KEY = "peroun.notifySounds";
const SOUNDS: Sounds = { needsYou: true, finished: false, failed: true };

export function sounds(): Sounds {
  let got: Record<string, unknown> = {};
  try {
    got = JSON.parse(localStorage.getItem(SOUNDS_KEY) ?? "{}") ?? {};
  } catch {}
  const out = { ...SOUNDS };
  for (const k of Object.keys(SOUNDS) as (keyof Sounds)[])
    if (typeof got[k] === "boolean") out[k] = got[k];
  return out;
}

export function setSounds(next: Sounds): void {
  try {
    localStorage.setItem(SOUNDS_KEY, JSON.stringify(next));
  } catch {}
}

async function send(kind: NotifyKind, title: string): Promise<TestResult> {
  const ticks = sounds();
  const sound = kind === "test" ? Object.values(ticks).some(Boolean) : ticks[kind];
  try {
    return await notifySend(kind, title, sound);
  } catch {
    return UNAVAILABLE;
  }
}

/** In front, sends only for a session out of view and with the in-front setting on. */
export async function notifyAttention(
  title: string,
  state: Attention,
  visible: boolean,
  sessionKey: string,
): Promise<void> {
  if (!notificationsEnabled()) return;
  if (await windowIsFocused()) {
    if (visible || !notifyInFront()) return;
    raiseNotice({ sessionKey, title, state });
  }
  record(await send(state, title));
}

const second = (signal?: AbortSignal) =>
  new Promise<void>((resolve, reject) => {
    if (signal?.aborted) return reject(signal.reason);
    const done = () => {
      clearTimeout(timer);
      reject(signal?.reason);
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", done);
      resolve();
    }, 1_000);
    signal?.addEventListener("abort", done, { once: true });
  });

/** Rejects when `signal` aborts the countdown; `inFront` tells whether the window was focused. */
export async function sendTestNotification(
  opts: { delayS?: number; signal?: AbortSignal; onTick?: (left: number) => void } = {},
): Promise<TestResult & { inFront: boolean }> {
  const withNotice = notificationsEnabled() && notifyInFront();
  for (let left = opts.delayS ?? (withNotice ? 0 : TEST_NOTIFY_DELAY_S); left > 0; left--) {
    opts.onTick?.(left);
    await second(opts.signal);
    if (left === 1) opts.onTick?.(0);
  }
  const inFront = await windowIsFocused();
  if (withNotice) raiseNotice({ sessionKey: "", title: "Test notification", state: "finished" });
  return { ...(await send("test", "")), inFront };
}

export function lastNotifyProblem(): NotifyProblem | null {
  return problem;
}

export function onNotifyProblem(listener: (p: NotifyProblem | null) => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Zero clears the badge; platforms without a badge ignore it. */
export async function setBadge(count: number): Promise<void> {
  try {
    await windowSetBadge(count > 0 ? count : undefined);
  } catch {}
}
