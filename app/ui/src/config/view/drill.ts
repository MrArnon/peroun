import type { FormRequest, HookRequest, Level } from "../types";

/** What a drill-down shows: a form, the hook editor, or a choice of level that leads to one. */
export type Drill =
  | { kind: "form"; title: string; form: FormRequest }
  | { kind: "hook"; title: string; request: HookRequest }
  | { kind: "pick"; title: string; levels: Level[]; make(level: Level): Drill };

export type OpenDrill = (drill: Drill) => void;

/** One writable level goes straight to its drill-down; several ask which first. */
export const forLevel = (title: string, levels: Level[], make: (level: Level) => Drill): Drill =>
  levels.length === 1 && levels[0] ? make(levels[0]) : { kind: "pick", title, levels, make };
