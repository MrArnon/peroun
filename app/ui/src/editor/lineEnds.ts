import type { LineEnds } from "../api";

export type Ends = "lf" | "crlf";

// null: the file mixes line ends and nobody has chosen yet.
export function endsToWrite(read: LineEnds, chosen: Ends | null): Ends | null {
  if (chosen) return chosen;
  if (read === "mixed") return null;
  return read === "crlf" ? "crlf" : "lf";
}

export function endsLabel(read: LineEnds, chosen: Ends | null): string {
  const ends = chosen ?? read;
  return ends === "crlf" ? "CRLF" : ends === "mixed" ? "Mixed" : "LF";
}
