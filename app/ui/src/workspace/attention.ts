import type { AgentEvent } from "../agent-types";

export type Attention = "needsYou" | "finished" | "failed";

export type AttentionInput = AgentEvent | { kind: "answered"; requestId: string; summary?: string };

export const ATTENTION_LABEL: Record<Attention, string> = {
  needsYou: "Needs you",
  finished: "Finished",
  failed: "Failed",
};

/** `pending` counts the requests still waiting once `event` is applied. */
export function nextAttention(
  prev: Attention | null,
  event: AttentionInput,
  shown: boolean,
  pending: number,
): Attention | null {
  switch (event.kind) {
    case "permissionRequest":
    case "questionRequest":
    case "planRequest":
      return "needsYou";
  }
  if (pending > 0) return "needsYou";
  let next = prev === "needsYou" ? null : prev;
  switch (event.kind) {
    case "turnEnd":
      next = event.isError ? "failed" : "finished";
      break;
    case "error":
    case "closed":
      next = "failed";
      break;
  }
  return shown ? null : next;
}

export const NOTIFICATIONS_KEY = "peroun.notifications";

// Used when storage is blocked, so the choice still holds for this run.
let unsaved: boolean | null = null;

export function notificationsEnabled(): boolean {
  try {
    return localStorage.getItem(NOTIFICATIONS_KEY) !== "false";
  } catch {
    return unsaved ?? true;
  }
}

export function setNotificationsEnabled(on: boolean): void {
  unsaved = on;
  try {
    localStorage.setItem(NOTIFICATIONS_KEY, on ? "true" : "false");
  } catch {}
}
