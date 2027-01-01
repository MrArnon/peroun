import { cycle } from "./needYouCycle";
import { type Action, domId, needingYou, tabOfKey, type WorkspaceState } from "./store";

// The panel shows once the activation renders; its question or permission card, else its
// message box, takes the focus.
const focusWhenShown = (key: string, frames = 60) => {
  const panel = document.getElementById(`panel-${domId(`chat:${key}`)}`);
  if (panel && !panel.hidden) {
    const card = panel.querySelector<HTMLElement>(
      ".question-card button, .permission-card button, .plan-card button",
    );
    (card ?? panel.querySelector<HTMLElement>('textarea[aria-label="Message"]'))?.focus();
  } else if (frames > 0) requestAnimationFrame(() => focusWhenShown(key, frames - 1));
};

/** Needs you first, in Live sessions order, then the finished ones; the cycle picks the order. */
export function cycleNeedYou(
  dir: 1 | -1,
  now: number,
  s: WorkspaceState,
  dispatch: (a: Action) => void,
) {
  const since = (key: string) => s.attentionSince[key] ?? 0;
  const finished = Object.keys(s.attention).filter((k) => s.attention[k] === "finished");
  const key = cycle(
    dir,
    [
      ...needingYou(s).map((key) => ({ key, kind: "needsYou" as const, since: since(key) })),
      ...finished.map((key) => ({ key, kind: "finished" as const, since: since(key) })),
    ],
    now,
  );
  const tabId = key && tabOfKey(key);
  if (!key || !tabId || !s.tabs.some((t) => t.id === tabId)) return;
  dispatch({ type: "activate", tabId });
  requestAnimationFrame(() =>
    tabId.startsWith("pty:")
      ? document.getElementById(`tab-${domId(tabId)}`)?.focus()
      : focusWhenShown(key),
  );
}

// Settings loads on demand, so the row may take a few frames to appear.
const scrollWhenShown = (id: string, frames = 60) => {
  const el = document.getElementById(id);
  if (el) el.scrollIntoView({ block: "start" });
  else if (frames > 0) requestAnimationFrame(() => scrollWhenShown(id, frames - 1));
};

/** Unfolds Sessions in Settings and scrolls to the keep-awake rows. */
export const showAwake = () =>
  import("./SettingsView")
    .then((m) => m.unfoldSetting("sessions"))
    .then(() => scrollWhenShown("keep-awake"));
