import { memo } from "react";
import { Virtuoso } from "react-virtuoso";
import type { AgentResponse } from "../agent-types";
import { MarkdownText } from "../MarkdownText";
import { BlockedPrompt } from "./BlockedPrompt";
import { HooksItem } from "./HooksItem";
import { PermissionCard } from "./PermissionCard";
import { PlanCard } from "./PlanCard";
import { QuestionCard } from "./QuestionCard";
import type { ChatItem } from "./reducer";
import { ToolCard } from "./ToolCard";

type Props = {
  items: ChatItem[];
  onRespond: (requestId: string, response: AgentResponse) => void;
  onEdit: (text: string) => void;
};

const INITIAL_ITEMS = 40;

type Handlers = Pick<Props, "onRespond" | "onEdit">;

const ItemView = memo(function ItemView({
  item,
  onRespond,
  onEdit,
}: Handlers & { item: ChatItem }) {
  switch (item.kind) {
    case "user":
      return <div className="msg msg-user">{item.text}</div>;
    case "assistant":
      return (
        <div className="msg msg-assistant">
          {item.thinking && (
            <details>
              <summary>Thinking</summary>
              <MarkdownText text={item.thinking} />
            </details>
          )}
          <MarkdownText text={item.text} />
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
  return (
    <div className="message-list" role="log" aria-label="Messages">
      <Virtuoso
        data={items}
        initialItemCount={Math.min(items.length, INITIAL_ITEMS)}
        followOutput={(atBottom) => (atBottom ? "auto" : false)}
        computeItemKey={(n, item) => itemKey(item, n)}
        itemContent={(_, item) => <ItemView item={item} onRespond={onRespond} onEdit={onEdit} />}
      />
    </div>
  );
}
