import {
  type OutsideFiles,
  onOutsideFiles,
  outsideFilesTake,
  type ViewerFile,
  viewerOpenOutside,
} from "../api";

export const OUTSIDE_FILES_MAX = 20;
export const FOLDER_FROM_OUTSIDE = "Peroun opens files from outside; add a folder from New session";

function moreLine(n: number): string {
  return n === 1
    ? "1 more file was not opened; open it again"
    : `${n} more files were not opened; open them again`;
}

function refusal(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}

export function startOutsideOpen(deps: {
  show: (file: ViewerFile) => void;
  notice: (text: string) => void;
}): () => void {
  let alive = true;
  // One batch at a time, so files open in the order the system gave them.
  let queue: Promise<void> = Promise.resolve();

  // A pane shows one notice at a time, so a batch's lines go out together.
  const open = async (batch: OutsideFiles) => {
    const lines: string[] = [];
    for (const path of batch.paths.slice(0, OUTSIDE_FILES_MAX)) {
      if (!alive) return;
      try {
        const file = await viewerOpenOutside(path);
        if (alive) deps.show(file);
      } catch (e) {
        lines.push(refusal(e));
      }
    }
    if (!alive) return;
    const rest = batch.paths.length - OUTSIDE_FILES_MAX;
    if (rest > 0) lines.push(moreLine(rest));
    if (batch.foldersSkipped > 0) lines.push(FOLDER_FROM_OUTSIDE);
    if (lines.length > 0)
      deps.notice(lines.reduce((all, l) => `${all}${/[.!?]$/.test(all) ? " " : ". "}${l}`));
  };

  const take = () => {
    queue = queue
      .then(async () => {
        if (!alive) return;
        let batch: OutsideFiles | null;
        try {
          batch = await outsideFilesTake();
        } catch {
          return;
        }
        await open({
          paths: Array.isArray(batch?.paths) ? batch.paths : [],
          foldersSkipped: batch?.foldersSkipped ?? 0,
        });
      })
      .catch(() => {});
  };

  let unlisten = () => {};
  try {
    unlisten = onOutsideFiles(take);
  } catch {
    // Without the event, files that arrive later wait for the next start.
  }
  take();
  return () => {
    alive = false;
    unlisten();
  };
}
