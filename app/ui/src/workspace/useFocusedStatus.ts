import { useCallback, useSyncExternalStore } from "react";
import type { ChatStore } from "../chat/sessionStore";
import type { WorkspaceState } from "./store";

const noop = () => {};

/** The focused chat's mode, and its profile name unless it uses the user's own settings. */
export function useFocusedStatus(
  state: WorkspaceState,
  chats: ChatStore,
  profileNames: Record<string, string>,
): { mode: string | null; profile: string | undefined } {
  const active = state.panes.find((p) => p.id === state.focus)?.active;
  const tab = state.tabs.find((t) => t.id === active);
  const key = tab?.kind === "chat" ? tab.key : null;
  const subscribe = useCallback(
    (listener: () => void) => (key ? chats.subscribe(key, listener) : noop),
    [chats, key],
  );
  const mode = useSyncExternalStore(subscribe, () => (key ? chats.get(key).mode : null));
  const profileId = state.live.find((l) => l.key === key)?.profileId;
  const profile = profileId && profileId !== "inherit" ? profileNames[profileId] : undefined;
  return { mode, profile };
}
