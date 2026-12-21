import { type ReactNode, useEffect, useMemo, useState } from "react";
import Markdown from "react-markdown";
import { Virtuoso } from "react-virtuoso";
import remarkGfm from "remark-gfm";
import { getTranscript, type TranscriptItem } from "./api";

type Row =
  | { kind: "user" | "assistant"; text: string }
  | { kind: "malformed" }
  | { kind: "toolCall"; name: string; summary: string; result: string | null; isError: boolean }
  | { kind: "toolResult"; text: string; isError: boolean };

const INITIAL_ROWS = 40;

export function toRows(items: TranscriptItem[]): Row[] {
  const rows: Row[] = [];
  for (let i = 0; i < items.length; i++) {
    const item = items[i];
    if (item.kind === "toolCall") {
      const next = items[i + 1];
      const result = next?.kind === "toolResult" ? next : null;
      if (result) i++;
      rows.push({
        kind: "toolCall",
        name: item.name,
        summary: item.summary,
        result: result ? result.text : null,
        isError: result ? result.isError : false,
      });
    } else if (item.kind === "user" || item.kind === "assistant") {
      rows.push({ kind: item.kind, text: item.text });
    } else if (item.kind === "toolResult") {
      rows.push({ kind: "toolResult", text: item.text, isError: item.isError });
    } else {
      rows.push({ kind: "malformed" });
    }
  }
  return rows;
}

type InertProps = { children?: ReactNode; href?: string; alt?: string };

// Links and images from agent output never navigate or fetch anything.
const Inert = ({ children, href, alt }: InertProps) => (
  <span className="link" title={href}>
    {children ?? alt}
  </span>
);

function MarkdownText({ text }: { text: string }) {
  return (
    <Markdown remarkPlugins={[remarkGfm]} components={{ a: Inert, img: Inert }}>
      {text}
    </Markdown>
  );
}

function ToolCallRow({ row }: { row: Extract<Row, { kind: "toolCall" }> }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="tool-call">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
        {`${row.name} ${row.summary}`}
      </button>
      {open && (
        <pre className={row.isError ? "tool-result error" : "tool-result"}>
          {row.result ?? "(no result)"}
        </pre>
      )}
    </div>
  );
}

function RowView({ row }: { row: Row }) {
  switch (row.kind) {
    case "user":
    case "assistant":
      return (
        <div className={`message ${row.kind}`}>
          <MarkdownText text={row.text} />
        </div>
      );
    case "toolCall":
      return <ToolCallRow row={row} />;
    case "toolResult":
      return <pre className={row.isError ? "tool-result error" : "tool-result"}>{row.text}</pre>;
    case "malformed":
      return <div className="malformed">Unreadable line</div>;
  }
}

export type TranscriptViewProps = {
  sessionId: string;
  parentId?: string | null;
  onOpenTerminal?: (sessionId: string) => void;
};

export function TranscriptView({
  sessionId,
  parentId = null,
  onOpenTerminal,
}: TranscriptViewProps) {
  const [items, setItems] = useState<TranscriptItem[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    setItems(null);
    setError(null);
    getTranscript(sessionId)
      .then((r) => alive && setItems(r))
      .catch((e) => alive && setError(String(e)));
    return () => {
      alive = false;
    };
  }, [sessionId]);

  const rows = useMemo(() => (items ? toRows(items) : []), [items]);

  const isSubagent = parentId !== null;
  const header = (
    <div className="transcript-header">
      <button
        type="button"
        disabled={isSubagent}
        title={isSubagent ? "Resume the parent session" : undefined}
        onClick={() => onOpenTerminal?.(sessionId)}
      >
        Open in terminal
      </button>
    </div>
  );

  let body: ReactNode;
  if (error) body = <p role="alert">{error}</p>;
  else if (!items) body = <p>Loading…</p>;
  else if (rows.length === 0) body = <p>This session has no messages.</p>;
  else
    body = (
      <Virtuoso
        data={rows}
        initialItemCount={Math.min(rows.length, INITIAL_ROWS)}
        itemContent={(_, row) => (
          <div data-testid="transcript-item">
            <RowView row={row} />
          </div>
        )}
      />
    );
  return (
    <div className="transcript">
      {header}
      <div className="transcript-body">{body}</div>
    </div>
  );
}
