import { useEffect, useId, useRef, useState } from "react";
import { visibleLines, withMarks } from "../../changes/visible";
import {
  configHookRun,
  configHookSample,
  configSampleSessions,
  configSessionSample,
} from "../configApi";
import { MAX_SAMPLE_BYTES, NOT_SANDBOX_LINE } from "../limits";
import type { ConfigOverview, HookRow, HookRun, SampleSession } from "../types";
import { Code, errorText, Text } from "../view/text";
import { TEXT_OUTPUT_OPEN } from "./words";

const RUN_LINE =
  "The command runs as you, starting in an empty scratch folder, for at most 60 seconds, " +
  "with this input and without Peroun's keys. You will be asked to confirm it.";
const OUTCOMES: Record<HookRun["outcome"], string> = {
  continues: "Continues",
  context: "Continues; the output is added as context",
  blocks: "Blocks; the agent sees the error output",
  error: "A non-blocking error the agent shows you",
};

function cannotRun(row: HookRow | undefined): string | null {
  if (!row) return "This hook is no longer listed";
  if (row.level === "managed") return "Managed hooks cannot be test-run here";
  if (!row.on) return "This hook is turned off; turn it on to test-run it";
  if (row.type !== "command") return "Only command hooks can be test-run";
  return row.runnable ? null : "This hook cannot be test-run";
}

function sampleError(text: string): string | null {
  if (new TextEncoder().encode(text).length > MAX_SAMPLE_BYTES) {
    return `At most ${MAX_SAMPLE_BYTES.toLocaleString("en-US")} bytes`;
  }
  try {
    const value: unknown = JSON.parse(text);
    if (typeof value === "object" && value !== null && !Array.isArray(value)) return null;
  } catch {
    // shown below
  }
  return "Type a JSON object";
}

const CodeBlock = ({ text }: { text: string }) => (
  // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrollable block is reached by keyboard
  <pre className="cfg-hook-out" tabIndex={0}>
    <code>{visibleLines(text)}</code>
  </pre>
);

function Output({ label, text, cut }: { label: string; text: string; cut: number }) {
  return (
    <div className="cfg-section">
      <h3>{label}</h3>
      {text === "" ? <p className="cfg-line">Nothing</p> : <CodeBlock text={text} />}
      {cut > 0 && <p className="cfg-line">{cut.toLocaleString("en-US")} bytes not shown</p>}
    </div>
  );
}

function Result({ run }: { run: HookRun }) {
  return (
    <div className="cfg-section">
      {run.timedOut && <p className="cfg-warn">Stopped at the time limit</p>}
      {run.shell && (
        <p className="cfg-line">
          Shell: <Code text={run.shell} />
        </p>
      )}
      <p className="cfg-line">
        Exit code {run.code ?? "none"}, {(run.ms / 1000).toFixed(1)} s
      </p>
      {run.decision !== null && <CodeBlock text={run.decision} />}
      {run.stillOpen && <p className="cfg-warn">{TEXT_OUTPUT_OPEN}</p>}
      <Output label="Standard output" text={run.stdout} cut={run.stdoutCut} />
      <Output label="Standard error" text={run.stderr} cut={run.stderrCut} />
    </div>
  );
}

export function TestRun({ hookId, overview }: { hookId: string; overview: ConfigOverview }) {
  const row = overview.hooks.find((h) => h.id === hookId);
  const reason = cannotRun(row);
  return (
    <section aria-label="Test run" className="cfg-form cfg-hook-run">
      {row && (
        <dl className="cfg-hook-facts">
          <dt>Event</dt>
          <dd>
            <Code text={row.event} />
          </dd>
          <dt>Matcher</dt>
          <dd>{row.matcher === null ? "every" : <Code text={row.matcher} />}</dd>
          <dt>Command</dt>
          <dd>
            {row.commandHidden && row.command === "" ? "Hidden" : <CodeBlock text={row.command} />}
          </dd>
        </dl>
      )}
      {reason !== null ? <p className="cfg-warn">{reason}</p> : <Runner hookId={hookId} />}
    </section>
  );
}

// source: "" for the recorded sample, else the session's key
function useSample(hookId: string) {
  // recorded: undefined while asked, null when it could not be read
  const [recorded, setRecorded] = useState<string | null | undefined>(undefined);
  const [sample, setSample] = useState<string | null>(null);
  const [sessions, setSessions] = useState<SampleSession[]>([]);
  const [source, setSource] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [sourceError, setSourceError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const asked = useRef(0);
  useEffect(() => {
    let live = true;
    setPending(null);
    configHookSample(hookId).then(
      (s) => {
        if (!live) return;
        setRecorded(s);
        setSample(s);
      },
      (e: unknown) => {
        if (!live) return;
        setRecorded(null);
        setError(errorText(e));
      },
    );
    configSampleSessions(hookId).then(
      (list) => live && setSessions(list),
      () => {},
    );
    return () => {
      live = false;
      asked.current += 1;
    };
  }, [hookId]);
  const choose = (key: string) => {
    const ask = ++asked.current;
    setSourceError(null);
    setPending(key === "" ? null : key);
    if (key === "") {
      setSource("");
      setNote(null);
      if (typeof recorded === "string") setSample(recorded);
      return;
    }
    configSessionSample(hookId, key).then(
      (got) => {
        if (ask !== asked.current) return;
        setPending(null);
        setSource(key);
        setSample(got.sample);
        setNote(got.note);
      },
      (e: unknown) => {
        if (ask !== asked.current) return;
        setPending(null);
        setSourceError(errorText(e));
      },
    );
  };
  return {
    recorded,
    sample,
    setSample,
    sessions,
    source,
    pending,
    choose,
    note,
    sourceError,
    error,
    setError,
  };
}

function Runner({ hookId }: { hookId: string }) {
  const id = useId();
  const {
    recorded,
    sample,
    setSample,
    sessions,
    source,
    pending,
    choose,
    note,
    sourceError,
    error,
    setError,
  } = useSample(hookId);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<HookRun | null | undefined>(undefined);
  const invalid = sample === null ? null : sampleError(sample);
  const blocked = sample === null || invalid !== null || running || pending !== null;
  const run = () => {
    if (blocked) return;
    setRunning(true);
    setResult(undefined);
    setError(null);
    configHookRun(hookId, sample)
      .then(setResult, (e: unknown) => setError(errorText(e)))
      .finally(() => setRunning(false));
  };
  return (
    <>
      <p>{RUN_LINE}</p>
      <p className="cfg-warn">{NOT_SANDBOX_LINE}</p>
      {recorded !== undefined && (sample !== null || sessions.length > 0) && (
        <div className="cfg-field">
          <label htmlFor={`${id}-source`}>Sample</label>
          <select
            id={`${id}-source`}
            value={pending ?? source}
            aria-invalid={sourceError !== null}
            aria-describedby={sourceError !== null ? `${id}-source-error` : undefined}
            onChange={(e) => choose(e.target.value)}
          >
            <option value="" disabled={recorded === null}>
              Recorded
            </option>
            {sessions.map((s) => (
              <option key={s.key} value={s.key}>
                {withMarks(s.label)}
              </option>
            ))}
          </select>
          {pending !== null && (
            <span className="cfg-line" role="status">
              Reading the session…
            </span>
          )}
          {sourceError !== null && (
            <span id={`${id}-source-error`} className="cfg-error" role="alert">
              <Text text={sourceError} />
            </span>
          )}
        </div>
      )}
      {sample !== null && (
        <div className="cfg-field">
          <label htmlFor={id}>Sample input</label>
          <textarea
            id={id}
            className="cfg-code-field"
            rows={12}
            value={sample}
            spellCheck={false}
            aria-invalid={invalid !== null}
            aria-describedby={
              [note !== null && `${id}-note`, invalid !== null && `${id}-error`]
                .filter(Boolean)
                .join(" ") || undefined
            }
            onChange={(e) => setSample(e.target.value)}
          />
          {note !== null && (
            <span id={`${id}-note`} className="cfg-line">
              <Text text={note} />
            </span>
          )}
          {invalid !== null && (
            <span id={`${id}-error`} className="cfg-error">
              {invalid}
            </span>
          )}
        </div>
      )}
      <div className="cfg-actions">
        <button type="button" className="cfg-button" disabled={blocked} onClick={run}>
          {running ? "Running…" : "Run"}
        </button>
      </div>
      {error !== null && (
        <p className="cfg-error" role="alert">
          <Text text={error} />
        </p>
      )}
      <p className="cfg-hook-outcome" role="status">
        {running
          ? "Running…"
          : result === null
            ? "Not run"
            : result
              ? OUTCOMES[result.outcome]
              : ""}
      </p>
      {result && <Result run={result} />}
    </>
  );
}
