import { createContext } from "react";

export type Restartable = { key: string; busy: boolean };

// Open default-agent sessions by agent session id; the workspace provides it to the live list.
export const RestartContext = createContext<(id: string) => Restartable | undefined>(
  () => undefined,
);
