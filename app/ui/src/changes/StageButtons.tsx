import type { ReactNode } from "react";
import { currentPlatform } from "../keyboard";
import { Icon } from "../ui/icons";
import type { Act } from "./sides";
import { withMarks } from "./visible";

export const WORD: Record<Act, string> = { stage: "Stage", unstage: "Unstage", discard: "Discard" };
export const RESOLVE = "Mark as resolved";
export const HELD = "Wait for the running step to finish";

export const hintOf = (act: Act) =>
  act === "stage" ? "S" : act === "unstage" ? "U" : currentPlatform() === "mac" ? "⌫" : "Delete";

export const actOfKey = (key: string): Act | null =>
  key === "s" || key === "S"
    ? "stage"
    : key === "u" || key === "U"
      ? "unstage"
      : key === "Delete" || key === "Backspace"
        ? "discard"
        : null;

const shape = (d: string) => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.5"
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
  >
    <path d={d} />
  </svg>
);

const ICON: Record<Act | "resolve", ReactNode> = {
  stage: <Icon name="plus" />,
  unstage: shape("M3 8h10"),
  discard: shape("M5 4 2 7l3 3M2 7h7.5a3.5 3.5 0 0 1 0 7H7"),
  resolve: <Icon name="check" />,
};

export type ActProps = {
  // Why the button cannot run now, or null.
  held: string | null;
  busy: boolean;
  onRun: () => void;
};

function ActButton({
  name,
  tip,
  icon,
  text,
  held,
  busy,
  onRun,
}: ActProps & { name?: string; tip?: string; icon?: ReactNode; text?: string }) {
  return (
    <button
      type="button"
      className={text ? "changes-act-text" : "changes-act"}
      aria-label={name}
      title={tip}
      aria-disabled={held ? true : undefined}
      aria-description={held ?? undefined}
      aria-busy={busy ? true : undefined}
      onClick={() => {
        if (!held) onRun();
      }}
    >
      {busy ? (
        <span className="changes-spin" aria-hidden="true">
          <Icon name="spinner" />
        </span>
      ) : (
        icon
      )}
      {text}
    </button>
  );
}

// A row's action; a conflict's stage reads "Mark as resolved".
export function RowAct({
  act,
  path,
  conflicted,
  ...rest
}: ActProps & { act: Act; path: string; conflicted: boolean }) {
  const word = conflicted ? RESOLVE : WORD[act];
  return (
    <ActButton
      name={`${word} ${withMarks(path)}`}
      tip={`${word} (${hintOf(act)})`}
      icon={ICON[conflicted ? "resolve" : act]}
      {...rest}
    />
  );
}

export function HunkAct({
  act,
  path,
  index,
  ...rest
}: ActProps & { act: Act; path: string; index: number }) {
  return (
    <ActButton
      name={`${WORD[act]} hunk ${index + 1} of ${withMarks(path)}`}
      tip={`${WORD[act]} this change`}
      icon={ICON[act]}
      {...rest}
    />
  );
}

export function ListAct({ act, ...rest }: ActProps & { act: Act }) {
  return <ActButton text={`${WORD[act]} all`} {...rest} />;
}
