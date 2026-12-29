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
  type DiffSide,
  type FileDiff,
  gitChanges,
  gitFileDiff,
  openPath,
  resolvePath,
  type StatusList,
} from "../api";
import { dirtyPaths, subscribeDirty } from "../editor/dirty";
import { gitFileDiffSide, gitStatus } from "../editor/editorApi";
import { OpenFileContext } from "../viewer/openFile";
import { FileRows, PathList, SideRows } from "./FileRows";
import { HunkView } from "./HunkView";
import { SideSwitch } from "./SideSwitch";
import { countsOf, insideFolder, rowsFor, type Side } from "./sides";
import { touchedFiles } from "./touched";
import type { ChangesViewProps } from "./types";
import { visibleText } from "./visible";
import "./changes.css";

type Scope = "session" | "folder";

let lastSide: Side = "all";

const NOTE: Record<Side, string> = {
  all: "Compared with the last commit",
  staged: "Staged, compared with the last commit",
  unstaged: "Not staged, compared with the staged version",
};

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

function DiffBody({ diff, resetKey }: { diff: FileDiff; resetKey: string }) {
  if (diff.binary) return <p className="changes-note">Binary file</p>;
  if (diff.tooLarge) return <p className="changes-note">Too large to show</p>;
  return diff.hunks.length > 0 ? <HunkView hunks={diff.hunks} resetKey={resetKey} /> : null;
}

function inWorkTree(status: StatusList | null, path: string) {
  const mine = status?.entries.filter((e) => e.path === path) ?? [];
  if (mine.some((e) => e.untracked)) return true;
  return !mine.some((e) => e.unstaged === "deleted" || (e.staged === "deleted" && !e.unstaged));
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
  const [diffKey, setDiffKey] = useState("");
  const [tick, setTick] = useState(0);
  const [side, pickSide] = useState<Side>(lastSide);
  // A new object on every read, so each read shows the open diff again.
  const [read, setRead] = useState<{ status: StatusList } | null>(null);
  const status = read?.status ?? null;
  const [statusError, setStatusError] = useState<string | null>(null);
  const [statusDone, setStatusDone] = useState(false);
  const shownRef = useRef(shown);
  shownRef.current = shown;
  const shownKey = useRef<string | null>(null);
  const listRun = useRef(0);
  const diffRun = useRef(0);
  const statusRun = useRef(0);
  // Without a status, "All" still works: it does not need one.
  const effective: Side = status?.repo || !statusDone ? side : "all";

  // from: the side to diff, or null for the work tree against the last commit
  const show = useCallback(
    (path: string | null, from: DiffSide | null = null) => {
      const key = path === null ? null : `${from}:${path}`;
      if (key !== shownKey.current) setDiff(null);
      shownKey.current = key;
      setShown(path);
      const run = ++diffRun.current;
      if (path === null) return;
      (from ? gitFileDiffSide(cwd, path, from) : gitFileDiff(cwd, path)).then(
        (d) => {
          if (run !== diffRun.current) return;
          setDiff(d);
          setDiffKey(key ?? "");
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
    const run = ++listRun.current;
    if (!visible || effective !== "all") return;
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
  }, [cwd, scope, settled, tick, show, visible, effective]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `settled` and `tick` are the triggers
  useEffect(() => {
    if (!visible) return;
    const run = ++statusRun.current;
    Promise.resolve()
      .then(() => gitStatus(cwd))
      .then(
        (answer) => {
          if (run !== statusRun.current) return;
          setRead(answer ? { status: answer } : null);
          setStatusError(null);
          setStatusDone(true);
        },
        (e) => {
          if (run !== statusRun.current) return;
          setStatusError(message(e));
          setStatusDone(true);
        },
      );
  }, [cwd, settled, tick, visible]);

  const rows = useMemo(
    () => (read?.status.repo && effective !== "all" ? rowsFor(read.status, effective) : null),
    [read, effective],
  );
  const showRow = useCallback(
    (path: string) => {
      if (effective === "all") return;
      const row = rows?.find((r) => r.path === path);
      show(path, row?.mark === "conflicted" ? null : effective);
    },
    [rows, effective, show],
  );
  useEffect(() => {
    if (!rows) return;
    const kept = rows.find((r) => r.path === shownRef.current) ?? rows[0];
    if (kept) showRow(kept.path);
    else show(null);
  }, [rows, showRow, show]);

  // A save in this folder changes what git sees.
  useEffect(() => {
    const mine = () => new Set(dirtyPaths().filter((p) => insideFolder(p, cwd)));
    let before = mine();
    return subscribeDirty(() => {
      const now = mine();
      const saved = [...before].some((p) => !now.has(p));
      before = now;
      if (saved) setTick((t) => t + 1);
    });
  }, [cwd]);

  const choose = (next: Side) => {
    lastSide = next;
    pickSide(next);
    diffRun.current++;
    shownKey.current = null;
    setDiff(null);
  };
  const counts = useMemo(
    () => (status && !statusError ? countsOf(status) : null),
    [status, statusError],
  );

  const open = (path: string) =>
    resolvePath(cwd, path)
      .then((abs) => {
        if (!abs) return setError("The file is not in this folder any more.");
        setError(null);
        return openFile ? openFile(abs, { mode: "diff", cwd }) : openPath(abs);
      })
      .catch((e) => setError(message(e)));

  const all = effective === "all";
  const shownFile = all
    ? list?.repo
      ? list.files.find((f) => f.path === shown)
      : undefined
    : rows?.find((r) => r.path === shown);
  const gone = !shownFile
    ? false
    : "status" in shownFile
      ? shownFile.status === "deleted"
      : !inWorkTree(status, shownFile.path);
  const listed = new Set(list?.files.flatMap((f) => (f.oldPath ? [f.path, f.oldPath] : [f.path])));
  const ignored = new Set(list?.ignored);
  const unchanged =
    scope === "session" && list?.repo && !list.truncated
      ? touched.inside.filter((p) => !listed.has(p) && !ignored.has(p)).length
      : 0;
  const empty = all && scope === "session" && touched.inside.length === 0;
  // "All" works without a status, so a failed status read only drops the counts there.
  const shownError = error ?? (all ? null : statusError);

  return (
    <section className="changes" aria-label="Changes">
      <header className="changes-header">
        <h2 className="changes-title">Changes</h2>
        <p className="changes-folder">{visibleText(cwd)}</p>
        <p className="changes-note">{NOTE[effective]}</p>
        <button type="button" onClick={() => setTick((t) => t + 1)}>
          Refresh
        </button>
      </header>
      {shownError && (
        <p role="alert" className="changes-error">
          {shownError}
        </p>
      )}
      {status?.repo && <SideSwitch side={side} counts={counts} onChange={choose} />}
      {all && (
        <fieldset className="changes-scope">
          <legend>Files</legend>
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
      )}
      <div className="changes-body">
        <div className="changes-list">
          {empty && <p className="changes-note">This session has not changed any files yet.</p>}
          {all && !empty && list && !list.repo && (
            <>
              <p className="changes-note">Diffs need a git repository.</p>
              <PathList paths={touched.inside} />
            </>
          )}
          {all && !empty && list?.repo && (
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
          {all && scope === "session" && (
            <PathList title="Outside this folder" paths={touched.outside} />
          )}
          {rows && (
            <>
              <SideRows rows={rows} shown={shown} onShow={showRow} />
              {rows.length === 0 && (
                <p className="changes-note">
                  {effective === "staged" ? "Nothing is staged." : "Nothing is left to stage."}
                </p>
              )}
              {status?.truncated && (
                <p className="changes-note">More files changed than are listed.</p>
              )}
            </>
          )}
        </div>
        {shownFile && (
          <div className="changes-diff-pane">
            <div className="changes-diff-header">
              <span className="changes-path">{visibleText(shownFile.path)}</span>
              {!gone && (
                <button type="button" onClick={() => open(shownFile.path)}>
                  Open
                </button>
              )}
            </div>
            {diff && <DiffBody diff={diff} resetKey={diffKey} />}
          </div>
        )}
      </div>
    </section>
  );
}
