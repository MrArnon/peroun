import {
  lazy,
  type ReactNode,
  Suspense,
  useCallback,
  useContext,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { createPortal } from "react-dom";
import {
  type ChangeList,
  type DiffSide,
  type FileDiff,
  type GitStep,
  gitChanges,
  gitFileDiff,
  openPath,
  resolvePath,
  type StatusList,
} from "../api";
import { dirtyPaths, subscribeDirty } from "../editor/dirty";
import { gitFileDiffSide, gitStatus } from "../editor/editorApi";
import { ContextMenu, type MenuChoice } from "../explorer/ContextMenu";
import { OpenFileContext } from "../viewer/openFile";
import { repoChanged } from "../workspace/repoSignal";
import { FileRows, PathList, type RowActions, SideRows } from "./FileRows";
import { HunkView } from "./HunkView";
import { SideSwitch } from "./SideSwitch";
import { actOfKey, HELD, HunkAct, hintOf, ListAct, RESOLVE, RowAct, WORD } from "./StageButtons";
import { type StepProblem, StepStatus } from "./StepStatus";
import {
  gitDiscard,
  gitDiscardHunk,
  gitStage,
  gitStageHunk,
  gitUnstage,
  gitUnstageHunk,
} from "./scmApi";
import {
  type Act,
  actsFor,
  countsOf,
  entriesByPath,
  insideFolder,
  listPaths,
  rowsFor,
  type Side,
  samePath,
} from "./sides";
import { touchedFiles } from "./touched";
import type { ChangesViewProps } from "./types";
import { visibleText, withMarks } from "./visible";
import "./changes.css";

type Scope = "session" | "folder";

const SourceControl = lazy(() => import("./scm/SourceControl"));

let lastSide: Side = "all";

const NOTE: Record<Side, string> = {
  all: "Compared with the last commit",
  staged: "Staged, compared with the last commit",
  unstaged: "Not staged, compared with the staged version",
};

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

const PARTS_NOTE = "Pick Not staged or Staged to act on parts of a file";
const HUNK_ACTS: Record<"staged" | "unstaged", Act[]> = {
  staged: ["unstage"],
  unstaged: ["stage", "discard"],
};
const NONE: Record<Act, string> = {
  stage: "No file here to stage",
  unstage: "No file here to unstage",
  discard: "No file here to discard",
};
const FILE_CALL = { stage: gitStage, unstage: gitUnstage, discard: gitDiscard };
const HUNK_CALL = { stage: gitStageHunk, unstage: gitUnstageHunk, discard: gitDiscardHunk };

function DiffBody({
  diff,
  resetKey,
  actions,
}: {
  diff: FileDiff;
  resetKey: string;
  actions?: (index: number) => ReactNode;
}) {
  if (diff.binary) return <p className="changes-note">Binary file</p>;
  if (diff.tooLarge) return <p className="changes-note">Too large to show</p>;
  return diff.hunks.length > 0 ? (
    <HunkView hunks={diff.hunks} resetKey={resetKey} actions={actions} />
  ) : null;
}

function inWorkTree(status: StatusList | null, path: string) {
  const mine = status?.entries.filter((e) => e.path === path) ?? [];
  if (mine.some((e) => e.untracked)) return true;
  return !mine.some((e) => e.unstaged === "deleted" || (e.staged === "deleted" && !e.unstaged));
}

export default function ChangesView({
  sessionKey,
  cwd,
  store,
  visible = true,
  onOpenTerminal,
}: ChangesViewProps) {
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

  const [busy, setBusy] = useState<string | null>(null);
  const busyRef = useRef<string | null>(null);
  const [problem, setProblem] = useState<StepProblem | null>(null);
  const [menu, setMenu] = useState<{ path: string; at: { x: number; y: number } } | null>(null);
  const listBox = useRef<HTMLDivElement>(null);
  const entries = useMemo(() => entriesByPath(status), [status]);
  // The commit box's own step holds the rows, and theirs hold it.
  const [scmBusy, setScmBusy] = useState(false);
  const scmBusyRef = useRef(false);
  const held = busy || scmBusy ? HELD : null;
  const onScmBusy = useCallback((on: boolean) => {
    scmBusyRef.current = on;
    setScmBusy(on);
  }, []);
  const onScmChanged = useCallback(() => {
    setTick((t) => t + 1);
    repoChanged(cwd);
  }, [cwd]);

  // A step started from a row hands focus to the row in its place once the list is redrawn.
  const keep = useRef<{ at: number; armed: boolean } | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the rows are redrawn
  useEffect(() => {
    const k = keep.current;
    if (!k?.armed) return;
    keep.current = null;
    const box = listBox.current;
    const now = document.activeElement;
    if (!box || (now && now !== document.body && now.isConnected)) return;
    const rows = box.querySelectorAll<HTMLElement>("[data-path]");
    const next =
      rows[Math.min(k.at, rows.length - 1)] ??
      box.querySelector<HTMLElement>(".changes-bulk button");
    next?.focus();
  }, [rows, list]);

  // One step at a time; a cancelled one changes nothing and says nothing.
  const step = (key: string, call: () => Promise<GitStep>) => {
    busyRef.current = key;
    setBusy(key);
    setProblem(null);
    Promise.resolve()
      .then(call)
      .catch(
        (e): GitStep => ({
          kind: "failed",
          code: "other",
          reason: message(e),
          hook: null,
          output: "",
        }),
      )
      .then((result) => {
        busyRef.current = null;
        setBusy(null);
        if (result.kind !== "done") keep.current = null;
        else if (keep.current) keep.current.armed = true;
        if (result.kind === "cancelled") return;
        if (result.kind === "failed") {
          setProblem({ reason: result.reason, output: result.output });
          return;
        }
        setTick((t) => t + 1);
        repoChanged(cwd);
      });
  };

  // An editor's unsaved text stops a discard before the core asks anything.
  const unsaved = (paths: string[]) => {
    const dirty = dirtyPaths();
    const kept = paths.filter((p) => dirty.some((d) => samePath(d, cwd, p)));
    if (kept.length === 0) return false;
    const verb = kept.length === 1 ? "has" : "have";
    setProblem({
      reason: `${kept.map(withMarks).join(", ")} ${verb} unsaved changes; save or discard them first`,
      output: "",
    });
    return true;
  };

  const runAct = (act: Act, paths: string[], key: string, row?: string) => {
    if (busyRef.current || scmBusyRef.current || paths.length === 0) return;
    if (act === "discard" && unsaved(paths)) return;
    const shownRows = [...(listBox.current?.querySelectorAll<HTMLElement>("[data-path]") ?? [])];
    const at = shownRows.findIndex((b) => b.dataset.path === row);
    keep.current = row !== undefined && at >= 0 ? { at, armed: false } : null;
    step(key, () => FILE_CALL[act](cwd, paths));
  };
  const runHunk = (act: Act, path: string, index: number, id: string) => {
    if (busyRef.current || scmBusyRef.current) return;
    if (act === "discard" && unsaved([path])) return;
    keep.current = null;
    step(`hunk:${act}:${index}`, () => HUNK_CALL[act](cwd, path, index, id));
  };
  const live = useRef({ runAct, runHunk });
  live.current = { runAct, runHunk };

  const rowActions = useMemo<RowActions>(() => {
    const actsOf = (path: string) => actsFor(entries.get(path), effective);
    const key = (act: Act, path: string) => `row:${act}:${path}`;
    return {
      render: (path) =>
        actsOf(path).map((act) => (
          <RowAct
            key={act}
            act={act}
            path={path}
            conflicted={entries.get(path)?.conflicted ?? false}
            held={held}
            busy={busy === key(act, path)}
            onRun={() => live.current.runAct(act, [path], key(act, path), path)}
          />
        )),
      onKey: (path, e) => {
        if (e.metaKey || e.ctrlKey || e.altKey) return;
        if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
          e.preventDefault();
          const box = e.currentTarget.getBoundingClientRect();
          if (actsOf(path).length) setMenu({ path, at: { x: box.left, y: box.bottom } });
          return;
        }
        const act = actOfKey(e.key);
        if (!act || !actsOf(path).includes(act)) return;
        e.preventDefault();
        live.current.runAct(act, [path], key(act, path), path);
      },
      onMenu: (path, at) => {
        if (actsOf(path).length) setMenu({ path, at });
      },
    };
  }, [entries, effective, held, busy]);

  const menuChoices = (path: string): MenuChoice[] => {
    const conflicted = entries.get(path)?.conflicted ?? false;
    return actsFor(entries.get(path), effective).map((act) => ({
      key: act,
      label: conflicted ? RESOLVE : WORD[act],
      hint: hintOf(act),
      disabled: held ?? undefined,
      run: () => live.current.runAct(act, [path], `row:${act}:${path}`, path),
    }));
  };
  const closeMenu = useCallback((refocus: boolean) => {
    setMenu((m) => {
      if (m && refocus) {
        const rows = listBox.current?.querySelectorAll<HTMLElement>("[data-path]") ?? [];
        const target = [...rows].find((b) => b.dataset.path === m.path);
        queueMicrotask(() => target?.focus());
      }
      return null;
    });
  }, []);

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

  const shownPaths = all
    ? list?.repo && !empty
      ? list.files.map((f) => f.path)
      : null
    : (rows?.map((r) => r.path) ?? null);
  const bulk = shownPaths && status?.repo ? listPaths(shownPaths, entries, effective) : null;
  const shownMark = shownFile && "mark" in shownFile ? shownFile.mark : null;
  const hunkSide =
    !all &&
    diff &&
    !diff.binary &&
    !diff.tooLarge &&
    shownFile &&
    diffKey === `${effective}:${shownFile.path}` &&
    shownMark !== "untracked" &&
    shownMark !== "conflicted"
      ? effective
      : null;
  const hunkPath = shownFile?.path ?? null;
  const hunkActions = useMemo(() => {
    if (!hunkSide || !diff || hunkPath === null) return undefined;
    return (n: number) =>
      HUNK_ACTS[hunkSide].map((act) => (
        <HunkAct
          key={act}
          act={act}
          path={hunkPath}
          index={n}
          held={held}
          busy={busy === `hunk:${act}:${n}`}
          onRun={() => live.current.runHunk(act, hunkPath, n, diff.hunks[n].id)}
        />
      ));
  }, [hunkSide, hunkPath, diff, held, busy]);
  const allPaths = status?.repo ? status.entries.map((e) => e.path) : [];
  const unstagedAll = listPaths(allPaths, entries, "unstaged").stage;
  const anyStaged = !!status?.entries.some((e) => e.staged && !e.conflicted && !e.ignored);
  const partsNote =
    all && status?.repo && diff && !diff.binary && !diff.tooLarge && diff.hunks.length > 0;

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
      {status?.repo && (
        <Suspense fallback={null}>
          <SourceControl
            cwd={cwd}
            visible={visible}
            tick={tick}
            settled={settled}
            staged={anyStaged}
            unstaged={unstagedAll}
            held={busy ? HELD : null}
            onBusy={onScmBusy}
            onChanged={onScmChanged}
            onOpenTerminal={onOpenTerminal}
          />
        </Suspense>
      )}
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
      <StepStatus problem={problem} />
      <div className="changes-body">
        <div className="changes-list" ref={listBox}>
          {bulk && (
            <div className="changes-bulk">
              {(["stage", "unstage", "discard"] as const).map((act) => (
                <ListAct
                  key={act}
                  act={act}
                  held={held ?? (bulk[act].length === 0 ? NONE[act] : null)}
                  busy={busy === `list:${act}`}
                  onRun={() => live.current.runAct(act, bulk[act], `list:${act}`)}
                />
              ))}
            </div>
          )}
          {empty && <p className="changes-note">This session has not changed any files yet.</p>}
          {all && !empty && list && !list.repo && (
            <>
              <p className="changes-note">Diffs need a git repository.</p>
              <PathList paths={touched.inside} />
            </>
          )}
          {all && !empty && list?.repo && (
            <>
              <FileRows
                files={list.files}
                shown={shown}
                onShow={show}
                actions={status?.repo ? rowActions : undefined}
              />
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
              <SideRows rows={rows} shown={shown} onShow={showRow} actions={rowActions} />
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
            {partsNote && <p className="changes-note">{PARTS_NOTE}</p>}
            {diff && <DiffBody diff={diff} resetKey={diffKey} actions={hunkActions} />}
          </div>
        )}
      </div>
      {menu &&
        // The view's size container would hold a fixed menu; the page's body does not.
        createPortal(
          <div className="changes-menu">
            <ContextMenu
              label={`Actions for ${withMarks(menu.path)}`}
              at={menu.at}
              choices={menuChoices(menu.path)}
              onClose={closeMenu}
            />
          </div>,
          document.body,
        )}
    </section>
  );
}
