import type { SessionRow } from "../api";

export type InterruptedLineProps = {
  row: SessionRow;
  canResume: boolean;
  /** `profileId`: the record's connection, which the resume keeps. */
  onResume: (profileId?: string | null) => void;
  onResumeAndFill: (text: string, profileId?: string | null) => void;
};

export function InterruptedLine(_props: InterruptedLineProps) {
  return null;
}

export default InterruptedLine;
