import { memo, useMemo, useState } from "react";
import { Virtuoso } from "react-virtuoso";
import type { AgentResponse } from "../agent-types";
import { MarkdownText } from "../MarkdownText";
import { Icon } from "../ui/icons";
import { BlockedPrompt } from "./BlockedPrompt";
import { groupItems, type RenderRow } from "./group";
import { HooksItem } from "./HooksItem";
import { PermissionCard } from "./PermissionCard";
import { PlanCard } from "./PlanCard";
import { thinkingPreview } from "./preview";
import { QuestionCard } from "./QuestionCard";
import type { ChatItem } from "./reducer";
import { ToolCard } from "./ToolCard";
import { ToolGroup } from "./ToolGroup";
import "./stream.css";

type Props = {
  items: ChatItem[];
  onRespond: (requestId: string, response: AgentResponse) => void;
  onEdit: (text: string) => void;
};

const INITIAL_ITEMS = 40;

type Handlers = Pick<Props, "onRespond" | "onEdit">;

// Thinking deltas leave the reply text alone, so they skip re-parsing it.
const Body = memo(function Body({ text, links }: { text: string; links: boolean }) {
  return <MarkdownText text={text} links={links} />;
});

const ItemView = memo(function ItemView({
  item,
  onRespond,
  onEdit,
}: Handlers & { item: ChatItem }) {
  switch (item.kind) {
    case "user":
      return (
        <div className="msg msg-user" data-role="user">
          <div className="msg-bubble">{item.text}</div>
        </div>
      );
    case "assistant":
      return (
        <div className="msg msg-assistant" data-role="assistant">
          {item.thinking && (
            <Thinking
              text={item.thinking}
              streaming={item.streaming}
              live={item.streaming && item.deltaThinking === true}
            />
          )}
          <div className="markdown">
            <Body text={item.text} links={!item.streaming} />
          </div>
        </div>
      );
    case "tool":
      return <ToolCard item={item} />;
    case "request": {
      const common = {
        status: item.status,
        summary: item.summary,
        onRespond: (r: AgentResponse) => onRespond(item.requestId, r),
      };
      const ev = item.event;
      if (ev.kind === "permissionRequest") return <PermissionCard event={ev} {...common} />;
      if (ev.kind === "questionRequest") return <QuestionCard event={ev} {...common} />;
      return <PlanCard event={ev} {...common} />;
    }
    case "blocked":
      return <BlockedPrompt prompt={item.prompt ?? ""} reason={item.reason} onEdit={onEdit} />;
    case "notice":
      return <div className="msg msg-notice">{item.text}</div>;
    case "hooks":
      return <HooksItem entries={item.entries} more={item.more} />;
  }
});

function Thinking({ text, streaming, live }: { text: string; streaming: boolean; live: boolean }) {
  const [open, setOpen] = useState(false);
  const preview = live && !open;
  return (
    <div className="thinking">
      <button
        type="button"
        className="thinking-toggle"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Icon name={open ? "chevron-down" : "chevron-right"} />
        Thinking
      </button>
      {preview && (
        <>
          <span className="thinking-preview" aria-hidden="true">
            {thinkingPreview(text)}
          </span>
          <span className="thinking-live" aria-hidden="true" />
        </>
      )}
      {open && (
        <div className="thinking-text markdown">
          <MarkdownText text={text} links={!streaming} />
        </div>
      )}
    </div>
  );
}

function rowKey(row: RenderRow, n: number): string {
  return row.kind === "readGroup" ? `g:${row.items[0].toolUseId}` : itemKey(row.item, n);
}

function itemKey(item: ChatItem, n: number): string {
  switch (item.kind) {
    case "assistant":
      return `a:${item.messageId}`;
    case "tool":
      return `t:${item.toolUseId}`;
    case "request":
      return `r:${item.requestId}`;
    default:
      return `${item.kind}:${n}`;
  }
}

export function MessageList({ items, onRespond, onEdit }: Props) {
  const rows = useMemo(() => groupItems(items), [items]);
  return (
    <div className="message-list" role="log" aria-label="Messages">
      <Virtuoso
        data={rows}
        initialItemCount={Math.min(rows.length, INITIAL_ITEMS)}
        followOutput={(atBottom) => (atBottom ? "auto" : false)}
        computeItemKey={(n, row) => rowKey(row, n)}
        itemContent={(_, row) => (
          <div className="chat-row">
            {row.kind === "readGroup" ? (
              <ToolGroup items={row.items} />
            ) : (
              <ItemView item={row.item} onRespond={onRespond} onEdit={onEdit} />
            )}
          </div>
        )}
      />
    </div>
  );
}
