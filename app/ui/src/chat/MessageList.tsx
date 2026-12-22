import { useEffect, useRef } from "react";
import type { AgentResponse } from "../agent-types";
import { MarkdownText } from "../MarkdownText";
import { BlockedPrompt } from "./BlockedPrompt";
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

function renderItem(item: ChatItem, props: Props) {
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
        onRespond: (r: AgentResponse) => props.onRespond(item.requestId, r),
      };
      const ev = item.event;
      if (ev.kind === "permissionRequest") return <PermissionCard event={ev} {...common} />;
      if (ev.kind === "questionRequest") return <QuestionCard event={ev} {...common} />;
      return <PlanCard event={ev} {...common} />;
    }
    case "blocked":
      return (
        <BlockedPrompt prompt={item.prompt ?? ""} reason={item.reason} onEdit={props.onEdit} />
      );
    case "notice":
      return <div className="msg msg-notice">{item.text}</div>;
  }
}

export function MessageList(props: Props) {
  const end = useRef<HTMLDivElement>(null);
  const count = props.items.length;
  // biome-ignore lint/correctness/useExhaustiveDependencies: scroll when items are added
  useEffect(() => {
    end.current?.scrollIntoView?.({ block: "end" });
  }, [count]);
  return (
    <div className="message-list" role="log" aria-label="Messages">
      {props.items.map((item, n) => (
        <div key={itemKey(item, n)}>{renderItem(item, props)}</div>
      ))}
      <div ref={end} />
    </div>
  );
}
