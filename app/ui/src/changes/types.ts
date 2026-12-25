import type { ChatStore } from "../chat/sessionStore";

export type ChangesViewProps = {
  sessionKey: string;
  cwd: string;
  store: ChatStore;
  visible?: boolean;
};
