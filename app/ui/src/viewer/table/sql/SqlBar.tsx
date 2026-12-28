import { useEffect, useId, useRef, useState } from "react";
import { currentPlatform } from "../../../keyboard";
import { tableQuery, tableQueryStop } from "../../viewerApi";
import { QUERY_RUNS_TOOL } from "../limits";
import { sqlDrafts } from "./drafts";
import type { SqlBarSlotProps } from "./SqlBarSlot";

const FIRST_SQL = "SELECT * FROM t LIMIT 100";
// The core keeps at most this many rows of a result; the byte cap can cut it sooner.
const QUERY_MAX_ROWS = 10_000;
const fmt = (n: number) => n.toLocaleString("en-US");
const text = (e: unknown) =>
  typeof e === "string" ? e : e instanceof Error ? e.message : "The query could not run";

export function SqlBar({ info, onResult }: SqlBarSlotProps) {
  const id = info.tableId;
  const [sql, setSql] = useState(() => sqlDrafts.get(id) ?? FIRST_SQL);
  const [running, setRunning] = useState(false);
  const [line, setLine] = useState("");
  const live = useRef(true);
  const fieldId = useId();
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);

  const run = () => {
    if (running) return;
    setRunning(true);
    setLine("");
    // The core closes the shown result when a new run starts.
    onResult(null);
    tableQuery(id, sql)
      .then(
        (out) => {
          if (out.kind === "result") onResult(out.table);
          if (!live.current) return;
          const rows = out.kind === "result" ? fmt(out.table.rows) : "";
          setLine(
            out.kind === "result"
              ? out.cut
                ? `${rows} rows (cut at ${fmt(QUERY_MAX_ROWS)})`
                : ""
              : out.kind === "error"
                ? out.text
                : out.kind === "refused"
                  ? out.line
                  : "Stopped",
          );
        },
        (e) => live.current && setLine(text(e)),
      )
      .finally(() => live.current && setRunning(false));
  };

  const [before, tool, after] = QUERY_RUNS_TOOL.split("`");
  return (
    <div className="tv-sql">
      <label className="visually-hidden" htmlFor={fieldId}>
        SQL query
      </label>
      <textarea
        id={fieldId}
        rows={3}
        spellCheck={false}
        value={sql}
        onChange={(e) => {
          setSql(e.target.value);
          sqlDrafts.set(id, e.target.value);
        }}
        onKeyDown={(e) => {
          const mod = currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;
          if (e.key !== "Enter" || !mod) return;
          e.preventDefault();
          run();
        }}
      />
      <div className="tv-sql-actions">
        <button type="button" disabled={running} onClick={run}>
          Run
        </button>
        {running && (
          <button type="button" onClick={() => void tableQueryStop(id).catch(() => {})}>
            Stop
          </button>
        )}
        <span className="tv-sql-note">
          {before}
          <code>{tool}</code>
          {after}
        </span>
      </div>
      <p className="tv-sql-line" role="status">
        {line}
      </p>
    </div>
  );
}

export default SqlBar;
