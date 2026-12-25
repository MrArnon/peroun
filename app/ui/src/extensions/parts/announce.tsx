import { createContext, useContext } from "react";

export type Line = { key: number; text: string; toast?: number };

/** Adds a message to the shared region; the returned function withdraws it. */
export type AnnounceFn = (text: string) => () => void;

export const Announce = createContext<AnnounceFn>(() => () => {});

export const useAnnounce = () => useContext(Announce);

// Mounted once and empty until a message arrives; each message is a new node, so a repeat is heard.
export function LiveRegion({ lines }: { lines: Line[] }) {
  return (
    <div className="visually-hidden" role="status" aria-live="polite" aria-relevant="additions">
      {lines.map((l) => (
        <p key={l.key}>{l.text}</p>
      ))}
    </div>
  );
}

const CONTROLS =
  'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

const usable = (el: HTMLElement | null | undefined): el is HTMLElement =>
  !!el &&
  el.isConnected &&
  !el.closest("[hidden], [inert]") &&
  el.getAttribute("aria-disabled") !== "true";

export const firstControl = (root: Element | null | undefined) =>
  [...(root?.querySelectorAll<HTMLElement>(CONTROLS) ?? [])].find(usable) ?? null;

// After a message goes away: the control that opened it, else the fallback.
export function focusAfterDismiss(
  opener: HTMLElement | null | undefined,
  fallback: () => HTMLElement | null | undefined,
) {
  if (usable(opener)) opener.focus();
  else fallback()?.focus();
}

export const openPanelControl = (from: Element | null) => {
  const view = from?.closest(".ext-view");
  return (
    firstControl(view?.querySelector(".ext-panel:not([hidden])")) ??
    view?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
  );
};
