import type { DemoScene } from "./scenes";

type Base = Omit<DemoScene, "live" | "history" | "layout">;

/** Scenes of the 1.3.0 release: the keep-awake indicator, the folded Settings and the Node panel. */
export const R130_STATES = [] as const;
export type R130State = (typeof R130_STATES)[number];

export const R130_TITLES: Record<R130State, string> = {};

export const isR130State = (s: string): s is R130State =>
  (R130_STATES as readonly string[]).includes(s);

export function r130Scene(
  _state: R130State,
  _base: Base,
  chat: DemoScene,
  _now: number,
): DemoScene {
  return chat;
}
