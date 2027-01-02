import { lazy, Suspense } from "react";
import type { SessionRow } from "../api";
import { canResume } from "./resumeAbility";

const ListedSession = lazy(() => import("./ListedSession"));
/** The interrupted line, loaded on demand for both places a listed session opens. */
export const InterruptedLine = lazy(() => import("./InterruptedLine"));

type Props = {
  row: SessionRow;
  onResume(profileId?: string | null): unknown;
  onResumeAndFill?(text: string, profileId?: string | null): unknown;
};

export function ListedSessionSlot({ row, onResume, onResumeAndFill }: Props) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <InterruptedLine
        row={row}
        canResume={canResume(row.agent)}
        onResume={onResume}
        onResumeAndFill={onResumeAndFill ?? ((_, profileId) => onResume(profileId))}
      />
      <ListedSession row={row} onResume={onResume} />
    </Suspense>
  );
}
