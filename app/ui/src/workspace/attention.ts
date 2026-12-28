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
export const NOTIFY_IN_FRONT_KEY = "peroun.notifications.inFront";

// The unsaved value holds the choice for this run when storage is blocked.
function storedSwitch(key: string, byDefault: boolean): [() => boolean, (on: boolean) => void] {
  let unsaved = byDefault;
  return [
    () => {
      try {
        const v = localStorage.getItem(key);
        return byDefault ? v !== "false" : v === "true";
      } catch {
        return unsaved;
      }
    },
    (on) => {
      unsaved = on;
      try {
        localStorage.setItem(key, String(on));
      } catch {}
    },
  ];
}

export const [notificationsEnabled, setNotificationsEnabled] = storedSwitch(
  NOTIFICATIONS_KEY,
  true,
);
export const [notifyInFront, setNotifyInFront] = storedSwitch(NOTIFY_IN_FRONT_KEY, false);
