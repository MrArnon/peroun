import { useEffect, useReducer } from "react";
import { hasDraft, subscribeDrafts } from "../chat/drafts";
import { DraftMark } from "./draftMarks";
import { InterruptedMark, interruptedRecord, subscribeInterrupted } from "./interruptedMarks";

export type RowMarksProps = {
  base: string;
  draftKey: string | null;
  /** Only history rows carry the interrupted mark. */
  interrupted?: { agentId: string; folder: string; agentSessionId: string } | null;
};

const ids = (base: string) => ({ interrupted: `interrupted-${base}`, draft: `draft-${base}` });
const drafted = (key: string | null) => key !== null && hasDraft(key);

/** Renders again when a draft or an interrupted record changes, so the marks' ids follow. */
export function useDraftsChanged(): void {
  const [, bump] = useReducer((n: number) => n + 1, 0);
  useEffect(() => {
    const drafts = subscribeDrafts(() => bump());
    const records = subscribeInterrupted(() => bump());
    return () => {
      drafts();
      records();
    };
  }, []);
}

/** The mark element ids a row adds to its `aria-describedby`. */
export function rowMarkIds({ base, draftKey, interrupted }: RowMarksProps): string[] {
  const at = ids(base);
  return [
    interrupted && interruptedRecord(interrupted) ? at.interrupted : "",
    drafted(draftKey) ? at.draft : "",
  ].filter(Boolean);
}

export function RowMarks({ base, draftKey, interrupted }: RowMarksProps) {
  const at = ids(base);
  return (
    <>
      {interrupted ? <InterruptedMark id={at.interrupted} {...interrupted} /> : null}
      {draftKey && drafted(draftKey) ? <DraftMark id={at.draft} draftKey={draftKey} /> : null}
    </>
  );
}
