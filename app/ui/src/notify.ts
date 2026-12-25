import { getCurrentWindow } from "@tauri-apps/api/window";
import { type NotifyFailure, type NotifyKind, type NotifyOutcome, notifySend } from "./api";
import { type Attention, notificationsEnabled } from "./workspace/attention";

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

async function send(kind: NotifyKind, title: string): Promise<TestResult> {
  try {
    return await notifySend(kind, title);
  } catch {
    return UNAVAILABLE;
  }
}

async function focused(): Promise<boolean> {
  try {
    return await getCurrentWindow().isFocused();
  } catch {
    return false;
  }
}

/** Sends while the session is out of view; a failure is recorded, never thrown. */
export async function notifyAttention(
  title: string,
  state: Attention,
  visible: boolean,
): Promise<void> {
  if (!notificationsEnabled()) return;
  if (visible && (await focused())) return;
  record(await send(state, title));
}

export function sendTestNotification(): Promise<TestResult> {
  return send("test", "");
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
    await getCurrentWindow().setBadgeCount(count > 0 ? count : undefined);
  } catch {}
}
