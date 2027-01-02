import { EMPTY_LAYOUT } from "../workspace/store";
import type { DemoScene } from "./scenes";

type Base = Omit<DemoScene, "live" | "history" | "layout">;

/** Scenes of the 1.3.0 release: the keep-awake indicator, the folded Settings and the Node panel. */
export const R130_STATES = [
  "p13-settings-folded",
  "p13-node-missing",
  "p13-node-old",
  "p13-keep-awake",
] as const;
export type R130State = (typeof R130_STATES)[number];

export const R130_TITLES: Record<R130State, string> = {
  "p13-settings-folded": "Settings at a first start, every category folded, Unfold all on top",
  "p13-node-missing": "The start area's Node.js guide when no Node.js was found, on macOS",
  "p13-node-old": "Settings → Agents with the guide for a Node.js older than 22",
  "p13-keep-awake": "The status bar's keep-awake icon while two sessions work",
};

export const isR130State = (s: string): s is R130State =>
  (R130_STATES as readonly string[]).includes(s);

const SEARCHED = ["/Users/demo/.volta/bin", "/opt/homebrew/bin", "/usr/local/bin"];

export function r130Scene(state: R130State, base: Base, chat: DemoScene, _now: number): DemoScene {
  const { "peroun.settingsFolded": _folded, ...storage } = chat.storage;
  switch (state) {
    case "p13-settings-folded":
      return { ...chat, storage };
    case "p13-node-missing":
      return {
        ...base,
        live: [],
        history: {},
        layout: EMPTY_LAYOUT,
        platform: "MacIntel",
        node: {
          state: "missing",
          path: null,
          version: null,
          major: null,
          endOfLife: null,
          searched: SEARCHED,
        },
      };
    case "p13-node-old":
      return {
        ...chat,
        storage: {
          ...storage,
          "peroun.settingsFolded": JSON.stringify([
            "appearance",
            "sessions",
            "chat",
            "notifications",
            "connections",
            "viewers",
            "languages",
          ]),
        },
        node: {
          state: "tooOld",
          path: "/usr/local/bin/node",
          version: "20.11.1",
          major: 20,
          endOfLife: "2026-04-30",
          searched: SEARCHED,
        },
      };
    case "p13-keep-awake":
      return {
        ...chat,
        live: chat.live.map((l) => ({ ...l, state: "running" })),
        power: { held: true, working: 2, note: null },
      };
  }
}
