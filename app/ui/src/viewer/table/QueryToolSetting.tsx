import { useEffect, useState } from "react";
import type { QueryTool } from "../../api";
import { queryTool, queryToolPick, queryToolReset } from "../viewerApi";

const reason = (e: unknown) =>
  typeof e === "string" ? e : e instanceof Error ? e.message : "The query tool could not be set";

export function QueryToolSetting() {
  const [tool, setTool] = useState<QueryTool | null>(null);
  const [problem, setProblem] = useState("");
  const [unread, setUnread] = useState("");

  const run = (call: () => Promise<QueryTool>) =>
    Promise.resolve()
      .then(() => call())
      .then(
        (t) => {
          if (t) setTool(t);
          setProblem("");
          setUnread("");
        },
        (e) => setProblem(reason(e)),
      );

  useEffect(() => {
    let live = true;
    Promise.resolve()
      .then(() => queryTool())
      .then(
        (t) => live && t && setTool(t),
        (e) => live && setUnread(reason(e)),
      );
    return () => {
      live = false;
    };
  }, []);

  const old = tool?.found && !tool.usable;
  return (
    <div>
      <p>
        {tool?.found && tool.path ? (
          <>
            Query tool: <code>duckdb</code> {tool.version ?? ""} at {tool.path}
          </>
        ) : tool ? (
          "No query tool found"
        ) : (
          "Query tool"
        )}
      </p>
      {old && (
        <p className="settings-hint">
          {tool.line ?? "This query tool is too old for safe use here"}
        </p>
      )}
      <p>
        <button type="button" onClick={() => void run(queryToolPick)}>
          Choose…
        </button>{" "}
        {tool?.chosen && (
          <button type="button" onClick={() => void run(queryToolReset)}>
            Use found
          </button>
        )}
      </p>
      {unread && <p className="settings-hint">{unread}</p>}
      <p role="status">{problem}</p>
    </div>
  );
}

export default QueryToolSetting;
