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

export function Code({ text }: { text: string }) {
  return <code>{visibleText(text)}</code>;
}

export function Text({ text }: { text: string }) {
  return <>{visibleText(text)}</>;
}

export function FromPlugin({ id }: { id: string }) {
  return (
    <p className="cfg-line">
      From plugin <Code text={id} />
    </p>
  );
}

const KIB = 1024;
export const sizeText = (bytes: number) =>
  bytes < KIB
    ? `${bytes} B`
    : bytes < KIB * KIB
      ? `${(bytes / KIB).toFixed(1)} KiB`
      : `${(bytes / KIB / KIB).toFixed(1)} MiB`;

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

/** The read-only line of each level the overview marks read-only. */
export const rulings = (overview: ConfigOverview): Partial<Record<Level, string>> =>
  Object.fromEntries(
    overview.levels.filter((l) => l.readOnly !== null).map((l) => [l.level, l.readOnly]),
  );

const EDITABLE: Level[] = ["local", "project", "user"];

/**
 * When read-only rulings leave a form no level to write, their lines, so its button can show
 * disabled with them; null while some level is writable or none was ruled.
 */
export const ruledOut = (
  overview: ConfigOverview,
  levels: Level[],
  eligible: Level[] = EDITABLE,
): string | null => {
  if (levels.length > 0) return null;
  const lines = overview.levels
    .filter((l) => eligible.includes(l.level) && EDITABLE.includes(l.level))
    .flatMap((l) => (l.readOnly === null ? [] : [l.readOnly]));
  return lines.length === 0 ? null : [...new Set(lines)].join(" ");
};

/** The levels a form or switch may write: neither managed nor command line, and not read-only. */
export const writableLevels = (overview: ConfigOverview): Level[] =>
  overview.levels
    .filter((l) => l.level !== "managed" && l.level !== "commandLine" && l.readOnly === null)
    .map((l) => l.level);

export const targetOf = (overview: ConfigOverview, level: Level): ConfigTarget => ({
  level,
  folder: overview.folder,
});
