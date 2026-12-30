import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { GitStep, RepoState } from "../../api";
import { HELD } from "../StageButtons";
import { type StepProblem, StepStatus } from "../StepStatus";
import {
  COMMIT_MESSAGE_MAX,
  gitCommit,
  gitCreateBranch,
  gitFetch,
  gitPull,
  gitPush,
  gitRepoState,
  gitStage,
  gitStepCancel,
  gitSwitch,
  STEP_NOTE_MS,
  STEP_STATUS_MS,
} from "../scmApi";
import { withMarks } from "../visible";
import { BranchMenu } from "./BranchMenu";
import { CommitBox } from "./CommitBox";
import { SyncButtons } from "./SyncButtons";
import "./scm.css";

export type SourceControlProps = {
  cwd: string;
  visible: boolean;
  // Changes on every refresh of the view, the rows' steps included.
  tick: number;
  // The agent's settled turn; its commits change the branch and the counts.
  settled?: unknown;
  staged: boolean;
  // Every listed change "Stage all and commit" stages.
  unstaged: string[];
  // Why a step cannot start now (the rows' own step), or null.
  held: string | null;
  onBusy: (busy: boolean) => void;
  onChanged: () => void;
  onOpenTerminal?: (cwd: string) => void;
};

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
const NO_GIT = "Git was not found";
const bytes = (text: string) => new TextEncoder().encode(text).length;
let lastId = 0;
const newStepId = () => `scm-${Date.now().toString(36)}-${++lastId}`;

type Running = { id: string; note: string };
const CANCELLED: GitStep = { kind: "cancelled" };

export function SourceControl(p: SourceControlProps) {
  const { cwd, visible, tick, onChanged, onBusy } = p;
  const [state, setState] = useState<RepoState | null>(null);
  const [stateError, setStateError] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [amend, setAmend] = useState(false);
  const filled = useRef<{ before: string; with: string } | null>(null);
  const [running, setRunning] = useState<Running | null>(null);
  // The running step, read before a re-render; `stopped` is set by Stop.
  const runningRef = useRef<{ stopped: boolean } | null>(null);
  const [noted, setNoted] = useState(false);
  const [line, setLine] = useState<string | null>(null);
  const [result, setResult] = useState<StepProblem | null>(null);
  const [pushFirst, setPushFirst] = useState(false);
  const timers = useRef<{ note?: number; line?: number }>({});
  const readRun = useRef(0);

  const read = useCallback(() => {
    const at = ++readRun.current;
    Promise.resolve()
      .then(() => gitRepoState(cwd))
      .then(
        (s) => {
          if (at !== readRun.current) return;
          setState(s);
          setStateError(null);
        },
        (e) => {
          if (at !== readRun.current) return;
          setState(null);
          setStateError(message(e).includes(NO_GIT) ? NO_GIT : "Could not read this repository");
        },
      );
  }, [cwd]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `tick` is the trigger
  useEffect(() => {
    if (visible) read();
  }, [visible, tick, p.settled, read]);

  useEffect(() => {
    const t = timers.current;
    return () => {
      clearTimeout(t.note);
      clearTimeout(t.line);
    };
  }, []);

  // A merge in progress starts the box with git's prepared message.
  const seeded = useRef(false);
  const merging = state?.operation === "merge" ? state.mergeMessage : null;
  useEffect(() => {
    if (merging === null) seeded.current = false;
    else if (!seeded.current) {
      seeded.current = true;
      setText((t) => (t === "" ? merging : t));
    }
  }, [merging]);

  const size = useMemo(() => bytes(text), [text]);

  const step = async (
    note: string,
    doneText: string,
    call: (id: string, stopped: () => boolean) => Promise<GitStep>,
  ): Promise<GitStep> => {
    if (runningRef.current) return CANCELLED;
    const id = newStepId();
    const run = { stopped: false };
    runningRef.current = run;
    onBusy(true);
    setRunning({ id, note });
    setLine(null);
    setResult(null);
    setPushFirst(false);
    clearTimeout(timers.current.line);
    timers.current.note = window.setTimeout(() => setNoted(true), STEP_NOTE_MS);
    const r = await Promise.resolve()
      .then(() => call(id, () => run.stopped))
      .catch(
        (e): GitStep => ({
          kind: "failed",
          code: "other",
          reason: message(e),
          hook: null,
          output: "",
        }),
      );
    clearTimeout(timers.current.note);
    runningRef.current = null;
    setNoted(false);
    setRunning(null);
    onBusy(false);
    if (r.kind === "done") {
      setLine(r.summary ?? doneText);
      timers.current.line = window.setTimeout(() => setLine(null), STEP_STATUS_MS);
      setResult(r.output ? { reason: null, output: r.output } : null);
    } else if (r.kind === "failed") {
      const terminal = r.code === "signIn" || r.code === "diverged";
      const open = p.onOpenTerminal;
      setResult({
        reason: r.reason,
        output: r.output,
        terminal: terminal && open ? () => open(cwd) : undefined,
      });
    }
    read();
    onChanged();
    return r;
  };

  const errorLine = stateError && <p className="changes-note scm-line">{stateError}</p>;
  if (!state?.repo) {
    if (!errorLine) return null;
    return (
      <div className="scm">
        {errorLine}
        <StepStatus problem={result} />
      </div>
    );
  }
  const s = state;

  const held = p.held ?? (running ? HELD : null);
  const op = s.operation && s.operation !== "merge" ? s.operation : null;
  const blocked =
    held ??
    (op ? `A ${op} is in progress; finish it in a terminal` : null) ??
    (amend && s.unborn ? "There is no commit to amend yet" : null);
  const textWhy =
    text.trim() === ""
      ? "Write a commit message"
      : size > COMMIT_MESSAGE_MAX
        ? `The message is longer than ${COMMIT_MESSAGE_MAX.toLocaleString("en")} bytes`
        : null;
  const commitWhy = blocked ?? (!amend && !p.staged ? "Stage changes to commit" : null) ?? textWhy;
  const stageAllWhy = blocked ?? textWhy;
  const afterCommitWhy =
    s.branch === null
      ? "Not on a branch"
      : s.remotes.length === 0
        ? "This repository has no remote"
        : !s.upstream && s.remotes.length > 1
          ? "Publish the branch first"
          : null;
  const pushTarget = s.upstream ? null : (s.remotes[0] ?? null);

  const commitWith = async (before?: () => Promise<GitStep>) => {
    const r = await step("Committing…", "Committed", async (id, stopped) => {
      const staged = before ? await before() : null;
      if (staged && staged.kind !== "done") return staged;
      return stopped() ? CANCELLED : gitCommit(cwd, text, amend, id);
    });
    if (r.kind !== "done") return r;
    setText("");
    setAmend(false);
    filled.current = null;
    if (s.upstream) setPushFirst(true);
    return r;
  };
  const push = (remote: string | null) =>
    step("Pushing…", "Pushed", (id) => gitPush(cwd, remote, id));
  // A remote branch becomes a local one of its own name.
  const toSwitch = (name: string, remote: boolean) =>
    void step("Switching…", `On ${withMarks(remote ? name.replace(/^[^/]*\//, "") : name)}`, (id) =>
      gitSwitch(cwd, name, id),
    );
  const create = (name: string) =>
    void step("Switching…", `On ${withMarks(name)}`, (id) => gitCreateBranch(cwd, name, id));
  const onAmend = (on: boolean) => {
    setAmend(on);
    if (on) {
      const last = s.lastMessage ?? "";
      filled.current = text === "" && last !== "" ? { before: text, with: last } : null;
      if (filled.current) setText(last);
    } else {
      if (filled.current && filled.current.with === text) setText(filled.current.before);
      filled.current = null;
    }
  };
  const stop = () => {
    if (!running) return;
    if (runningRef.current) runningRef.current.stopped = true;
    gitStepCancel(running.id).catch(() => {});
  };

  return (
    <div className="scm">
      <div className="scm-row">
        <BranchMenu cwd={cwd} state={s} held={held} onSwitch={toSwitch} onCreate={create} />
        <SyncButtons
          state={s}
          held={held}
          pushFirst={pushFirst}
          onPush={(remote) => void push(remote)}
          onPull={() => void step("Pulling…", "Pulled", (id) => gitPull(cwd, id))}
          onFetch={() => void step("Fetching…", "Fetched", (id) => gitFetch(cwd, id))}
        />
      </div>
      <CommitBox
        message={text}
        onMessage={setText}
        amend={amend}
        onAmend={onAmend}
        amendReason={s.unborn ? "There is no commit to amend yet" : null}
        commitReason={commitWhy}
        stageAllReason={stageAllWhy}
        pushReason={afterCommitWhy}
        showStageAll={!p.staged && p.unstaged.length > 0}
        pushFirst={pushFirst}
        onCommit={() => void commitWith()}
        onStageAllCommit={() => void commitWith(() => gitStage(cwd, p.unstaged))}
        onCommitPush={async () => {
          const r = await commitWith();
          if (r.kind === "done") await push(pushTarget);
        }}
      />
      <p className="scm-line" role="status">
        {running && noted && (
          <>
            <span>{running.note}</span>
            <button type="button" onClick={stop}>
              Stop
            </button>
          </>
        )}
        {!running && line && <span>{line}</span>}
      </p>
      <StepStatus problem={result} />
    </div>
  );
}

export default SourceControl;
