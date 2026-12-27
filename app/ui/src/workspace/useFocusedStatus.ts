import type { WorkspaceState } from "./store";

/** The focused chat's profile name, unless it uses the user's own settings, and its agent's id. */
export function useFocusedStatus(
  state: WorkspaceState,
  profileNames: Record<string, string>,
): { profile: string | undefined; agent: string | undefined } {
  const active = state.panes.find((p) => p.id === state.focus)?.active;
  const tab = state.tabs.find((t) => t.id === active);
  const key = tab?.kind === "chat" ? tab.key : null;
  const session = state.live.find((l) => l.key === key);
  const profileId = session?.profileId;
  const profile = profileId && profileId !== "inherit" ? profileNames[profileId] : undefined;
  return { profile, agent: session?.agentId ?? undefined };
}
