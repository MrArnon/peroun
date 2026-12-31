import { toolRowsScene } from "./release120Tools";
import type { DemoScene } from "./scenes";

/** Scenes of the 1.2.0 release: Settings in folded categories and the activity bar's ticks. */
export const P12_STATES = ["p12-settings-folds", "p12-activity-ticks", "p12-tool-rows"] as const;
export type P12State = (typeof P12_STATES)[number];

export const P12_TITLES: Record<P12State, string> = {
  "p12-settings-folds": "Settings in categories, Chat and Notifications folded, Fold all on top",
  "p12-activity-ticks":
    "The activity bar's checklist open with its ticks, two buttons hidden, Settings ticked and disabled",
  "p12-tool-rows": "Tool rows with file links, line counts and long tool names",
};

export const isP12State = (s: string): s is P12State =>
  (P12_STATES as readonly string[]).includes(s);

export function p12Scene(state: P12State, chat: DemoScene): DemoScene {
  if (state === "p12-activity-ticks") return chat;
  if (state === "p12-tool-rows") return toolRowsScene(chat);
  return {
    ...chat,
    storage: {
      ...chat.storage,
      "peroun.settingsFolded": JSON.stringify(["chat", "notifications"]),
    },
  };
}
