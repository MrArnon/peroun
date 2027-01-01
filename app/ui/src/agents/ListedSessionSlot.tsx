import { lazy, Suspense } from "react";
import type { SessionRow } from "../api";

const ListedSession = lazy(() => import("./ListedSession"));
/** The interrupted line, loaded on demand for both places a listed session opens. */
export const InterruptedLine = lazy(() =>
  import("./InterruptedLine").then((m) => ({ default: m.InterruptedLine })),
);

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
        canResume
        onResume={(profileId) => void onResume(profileId)}
        onResumeAndFill={(text, profileId) =>
          void (onResumeAndFill ? onResumeAndFill(text, profileId) : onResume(profileId))
        }
      />
      <ListedSession row={row} onResume={() => onResume()} />
    </Suspense>
  );
}
