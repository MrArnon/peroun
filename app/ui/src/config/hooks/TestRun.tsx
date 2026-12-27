import { useEffect, useId, useState } from "react";
import { visibleLines } from "../../changes/visible";
import { configHookRun, configHookSample } from "../configApi";
import { MAX_SAMPLE_BYTES, NOT_SANDBOX_LINE } from "../limits";
import type { ConfigOverview, HookRow, HookRun } from "../types";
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

function Runner({ hookId }: { hookId: string }) {
  const id = useId();
  const [sample, setSample] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<HookRun | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    configHookSample(hookId).then(
      (s) => live && setSample(s),
      (e: unknown) => live && setError(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, [hookId]);
  const invalid = sample === null ? null : sampleError(sample);
  const blocked = sample === null || invalid !== null || running;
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
            aria-describedby={invalid !== null ? `${id}-error` : undefined}
            onChange={(e) => setSample(e.target.value)}
          />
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
