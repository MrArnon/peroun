import type { WorkspaceState } from "./store";

/** The focused chat's profile name, unless it uses the user's own settings. */
export function useFocusedStatus(
  state: WorkspaceState,
  profileNames: Record<string, string>,
): { profile: string | undefined } {
  const active = state.panes.find((p) => p.id === state.focus)?.active;
  const tab = state.tabs.find((t) => t.id === active);
  const key = tab?.kind === "chat" ? tab.key : null;
  const profileId = state.live.find((l) => l.key === key)?.profileId;
  const profile = profileId && profileId !== "inherit" ? profileNames[profileId] : undefined;
  return { profile };
}
