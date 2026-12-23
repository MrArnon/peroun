const FOCUSABLE =
  'textarea:not([disabled]), button:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * Moves keyboard focus into a pane: its message box or terminal first, else its first control.
 * From inside that content it goes to the pane's selected tab, so a terminal can be left.
 */
export function focusInto(name: string) {
  const pane = document.querySelector<HTMLElement>(`section[aria-label="${name}"]`);
  if (!pane) return;
  const panel = pane.querySelector<HTMLElement>(".panel:not([hidden])");
  const selectedTab = pane.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]');
  if (panel && selectedTab && panel.contains(document.activeElement)) {
    selectedTab.focus();
    return;
  }
  const target =
    panel?.querySelector<HTMLElement>("textarea:not([disabled])") ??
    panel?.querySelector<HTMLElement>(FOCUSABLE) ??
    selectedTab ??
    pane.querySelector<HTMLElement>(FOCUSABLE);
  target?.focus();
}
