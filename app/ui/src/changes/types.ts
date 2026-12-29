import type { ChatStore } from "../chat/sessionStore";

export type ChangesViewProps = {
  sessionKey: string;
  cwd: string;
  store: ChatStore;
  visible?: boolean;
  // A terminal in the repository, for what Peroun cannot do itself.
  onOpenTerminal?: (cwd: string) => void;
};
