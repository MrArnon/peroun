import { useEffect, useState } from "react";
import { type FileDiff, gitFileDiff, type ViewerFile } from "../../../api";
import { gitFileDiffFull } from "../../viewerApi";

export type Answer = { diff: FileDiff | null; reason: string | null };

type Keyed = { key: string; answer: Answer };

const NOT_IN_REPO: Answer = { diff: null, reason: "Not in a git repository" };

const notShown = (d: FileDiff | undefined) =>
  d?.binary ? "Binary file" : d?.tooLarge ? "Too large to compare" : null;
const failure = (e: unknown) => {
  const text = e instanceof Error ? e.message : String(e);
  return /ignored by git/i.test(text) ? "Ignored by git" : text;
};

function ask(
  repo: { cwd: string; path: string } | undefined,
  fetch: (cwd: string, path: string) => Promise<FileDiff>,
  set: (answer: Answer) => void,
) {
  if (!repo) return;
  let live = true;
  Promise.resolve()
    .then(() => fetch(repo.cwd, repo.path))
    .then(
      (diff) => ({ diff: diff ?? null, reason: notShown(diff) }),
      (e) => ({ diff: null, reason: failure(e) }),
    )
    .then((answer) => live && set(answer));
  return () => {
    live = false;
  };
}

/** The whole-file answer, and the three-line one while `brief` is wanted. */
export function useChanges(file: ViewerFile, reloadKey: number, brief: boolean) {
  const cwd = file.repo?.cwd;
  const path = file.repo?.path;
  const key = `${cwd}\0${path}`;
  const [full, setFull] = useState<Keyed | null>(null);
  const [short, setShort] = useState<Keyed | null>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `reloadKey` is the trigger
  useEffect(
    () =>
      ask(
        cwd != null && path != null ? { cwd, path } : undefined,
        (c, p) => gitFileDiffFull(c, p),
        (answer) => setFull({ key, answer }),
      ),
    [key, reloadKey],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: `reloadKey` is the trigger
  useEffect(
    () =>
      ask(
        brief && cwd != null && path != null ? { cwd, path } : undefined,
        (c, p) => gitFileDiff(c, p),
        (answer) => setShort({ key, answer }),
      ),
    [key, reloadKey, brief],
  );

  // Another file's answer never overlays this one while its own is on the way.
  const own = (k: Keyed | null) => (k?.key === key ? k.answer : null);
  return { full: file.repo ? own(full) : NOT_IN_REPO, short: own(short) };
}
