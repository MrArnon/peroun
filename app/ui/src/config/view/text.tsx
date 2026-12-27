import { visibleText } from "../../changes/visible";
import type { ConfigOverview, ConfigTarget, Level, Masked } from "../types";

export const LEVEL_WORDS: Record<Level, string> = {
  managed: "Managed",
  commandLine: "Command line",
  local: "Local",
  project: "Project",
  user: "User",
};

export const TEXT_SECRET_FILE =
  "This file holds values that look like secrets, so it opens only in the forms";
export const TEXT_SET_EACH_SESSION =
  "Set for each session: the model, mode and connection you choose when you start one";
// The save outcome after which the review dialog offers "Review again", which calls onSave.
export const CONFLICT_LINE = "The file changed since it was read; review it again";
export const TEXT_OTHER_AGENTS = "Other agents keep their own configuration.";

export function Code({ text }: { text: string }) {
  return <code>{visibleText(text)}</code>;
}

export function Text({ text }: { text: string }) {
  return <>{visibleText(text)}</>;
}

export const errorText = (e: unknown) =>
  typeof e === "string" ? e : e instanceof Error ? e.message : String(e);

/** "A", "A and B", "A, B and C". */
export const joinWords = (words: string[]) =>
  words.length < 2 ? (words[0] ?? "") : `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;

export function MaskedValue({ value }: { value: Masked }) {
  if (value.kind === "hidden") return <span className="cfg-hidden">Hidden</span>;
  if (value.kind === "partly") return <Code text={value.text} />;
  const v = value.value;
  return <Code text={typeof v === "string" ? v : (JSON.stringify(v) ?? String(v))} />;
}

/** The levels a form or switch may write: neither managed nor command line, and not read-only. */
export const writableLevels = (overview: ConfigOverview): Level[] =>
  overview.levels
    .filter((l) => l.level !== "managed" && l.level !== "commandLine" && l.readOnly === null)
    .map((l) => l.level);

export const targetOf = (overview: ConfigOverview, level: Level): ConfigTarget => ({
  level,
  folder: overview.folder,
});
