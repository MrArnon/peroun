import {
  useCallback,
  useContext,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import {
  type ChangeList,
  type FileDiff,
  gitChanges,
  gitFileDiff,
  openPath,
  resolvePath,
} from "../api";
import { OpenFileContext } from "../viewer/openFile";
import { FileRows, PathList } from "./FileRows";
import { HunkView } from "./HunkView";
import { touchedFiles } from "./touched";
import type { ChangesViewProps } from "./types";
import { visibleText } from "./visible";
import "./changes.css";

type Scope = "session" | "folder";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

function DiffBody({ diff }: { diff: FileDiff }) {
  if (diff.binary) return <p className="changes-note">Binary file</p>;
  if (diff.tooLarge) return <p className="changes-note">Too large to show</p>;
  return diff.hunks.length > 0 ? <HunkView hunks={diff.hunks} /> : null;
}

export default function ChangesView({ sessionKey, cwd, store, visible = true }: ChangesViewProps) {
  const subscribe = useCallback(
    (listener: () => void) => store.subscribe(sessionKey, listener),
    [store, sessionKey],
  );
  const state = useSyncExternalStore(subscribe, () => store.get(sessionKey));
  const openFile = useContext(OpenFileContext);
  const touched = useMemo(() => touchedFiles(state.items, cwd), [state.items, cwd]);
  const touchedRef = useRef(touched);
  touchedRef.current = touched;
  // The transcript changes while the agent is idle when a turn ends; files have settled then.
  const settledRef = useRef(state.items);
  if (!state.running) settledRef.current = state.items;
  const settled = settledRef.current;

  const radios = useId();
  const [scope, setScope] = useState<Scope>("session");
  const [list, setList] = useState<ChangeList | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [shown, setShown] = useState<string | null>(null);
  const [diff, setDiff] = useState<FileDiff | null>(null);
  const [tick, setTick] = useState(0);
  const shownRef = useRef(shown);
  shownRef.current = shown;
  const listRun = useRef(0);
  const diffRun = useRef(0);

  const show = useCallback(
    (path: string | null) => {
      if (path !== shownRef.current) setDiff(null);
      setShown(path);
      const run = ++diffRun.current;
      if (path === null) return;
      gitFileDiff(cwd, path).then(
        (d) => {
          if (run !== diffRun.current) return;
          setDiff(d);
          setError(null);
        },
        (e) => run === diffRun.current && setError(message(e)),
      );
    },
    [cwd],
  );

  // A hidden tab waits: becoming visible runs the refresh it missed.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `settled` and `tick` are the triggers
  useEffect(() => {
    if (!visible) return;
    const run = ++listRun.current;
    const paths = scope === "session" ? touchedRef.current.inside : null;
    if (paths?.length === 0) {
      setList(null);
      setError(null);
      show(null);
      return;
    }
    gitChanges(cwd, paths).then(
      (answer) => {
        if (run !== listRun.current) return;
        setList(answer);
        setError(null);
        const files = answer.repo ? answer.files : [];
        const kept = files.find((f) => f.path === shownRef.current) ?? files[0];
        show(kept?.path ?? null);
      },
      (e) => run === listRun.current && setError(message(e)),
    );
  }, [cwd, scope, settled, tick, show, visible]);

  const open = (path: string) =>
    resolvePath(cwd, path)
      .then((abs) =>
        !abs
          ? setError("The file is not in this folder any more.")
          : openFile
            ? openFile(abs, { mode: "diff", cwd })
            : openPath(abs).then(() => setError(null)),
      )
      .catch((e) => setError(message(e)));

  const shownFile = list?.repo ? list.files.find((f) => f.path === shown) : undefined;
  const listed = new Set(list?.files.flatMap((f) => (f.oldPath ? [f.path, f.oldPath] : [f.path])));
  const ignored = new Set(list?.ignored);
  const unchanged =
    scope === "session" && list?.repo && !list.truncated
      ? touched.inside.filter((p) => !listed.has(p) && !ignored.has(p)).length
      : 0;
  const empty = scope === "session" && touched.inside.length === 0;

  return (
    <section className="changes" aria-label="Changes">
      <header className="changes-header">
        <h2 className="changes-title">Changes</h2>
        <p className="changes-folder">{visibleText(cwd)}</p>
        <p className="changes-note">Compared with the last commit</p>
        <button type="button" onClick={() => setTick((t) => t + 1)}>
          Refresh
        </button>
      </header>
      {error && (
        <p role="alert" className="changes-error">
          {error}
        </p>
      )}
      <fieldset className="changes-scope">
        <legend>Show</legend>
        <label>
          <input
            type="radio"
            name={radios}
            checked={scope === "session"}
            onChange={() => setScope("session")}
          />
          This session's files
        </label>
        <label>
          <input
            type="radio"
            name={radios}
            checked={scope === "folder"}
            onChange={() => setScope("folder")}
          />
          All changes in this folder
        </label>
      </fieldset>
      <div className="changes-body">
        <div className="changes-list">
          {empty && <p className="changes-note">This session has not changed any files yet.</p>}
          {!empty && list && !list.repo && (
            <>
              <p className="changes-note">Diffs need a git repository.</p>
              <PathList paths={touched.inside} />
            </>
          )}
          {!empty && list?.repo && (
            <>
              <FileRows files={list.files} shown={shown} onShow={show} />
              {scope === "folder" && list.files.length === 0 && (
                <p className="changes-note">No changes against the last commit.</p>
              )}
              {unchanged > 0 && (
                <p className="changes-note">
                  {unchanged === 1
                    ? "1 touched file has no changes against the last commit."
                    : `${unchanged} touched files have no changes against the last commit.`}
                </p>
              )}
              <PathList title="Not shown: ignored by git" paths={list.ignored} />
              {list.truncated && (
                <p className="changes-note">More files changed than are listed.</p>
              )}
            </>
          )}
          {scope === "session" && <PathList title="Outside this folder" paths={touched.outside} />}
        </div>
        {shownFile && (
          <div className="changes-diff-pane">
            <div className="changes-diff-header">
              <span className="changes-path">{visibleText(shownFile.path)}</span>
              {shownFile.status !== "deleted" && (
                <button type="button" onClick={() => open(shownFile.path)}>
                  Open
                </button>
              )}
            </div>
            {diff && <DiffBody diff={diff} />}
          </div>
        )}
      </div>
    </section>
  );
}
