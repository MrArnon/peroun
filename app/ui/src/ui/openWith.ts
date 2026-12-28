import type { MenuChoice } from "../explorer/ContextMenu";

export function openWithChoices(_id: () => Promise<string>): MenuChoice[] {
  return [];
}

export function canOpenWith(): boolean {
  return false;
}
