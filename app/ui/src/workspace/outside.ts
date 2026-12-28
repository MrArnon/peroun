import type { ViewerFile } from "../api";

export function startOutsideOpen(_deps: {
  show: (file: ViewerFile) => void;
  notice: (text: string) => void;
}): () => void {
  return () => {};
}
