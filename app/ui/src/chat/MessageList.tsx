import { lazy, memo, Suspense, useMemo, useState } from "react";
import { Virtuoso } from "react-virtuoso";
import type { AgentResponse } from "../agent-types";
import { AgentPlanSlot } from "../agents/AgentPlanSlot";
import { SignInSlot } from "../agents/SignInSlot";
import { visibleLines } from "../changes/visible";
import { MarkdownText } from "../MarkdownText";
import { Icon } from "../ui/icons";
import { BlockedPrompt } from "./BlockedPrompt";
import { Glyph } from "./glyphs";
import { groupItems, type RenderRow } from "./group";
import { thinkingPreview } from "./preview";
import type { ChatItem } from "./reducer";
import { ToolCard } from "./ToolCard";
import { ToolGroup } from "./ToolGroup";
import { TurnKey } from "./toolFold";
import "./stream.css";

const QuestionCard = lazy(() =>
  import("./QuestionCard").then((m) => ({ default: m.QuestionCard })),
);
const PlanCard = lazy(() => import("./PlanCard").then((m) => ({ default: m.PlanCard })));
const HooksItem = lazy(() => import("./HooksItem").then((m) => ({ default: m.HooksItem })));
const PermissionCard = lazy(() =>
  import("./PermissionCard").then((m) => ({ default: m.PermissionCard })),
);
const TurnFold = lazy(() => import("./turnFold"));
const MessageActions = lazy(() =>
  import("./MessageActions").then((m) => ({ default: m.MessageActions })),
);

type Props = {
  items: ChatItem[];
  onRespond: (requestId: string, response: AgentResponse) => void;
  onEdit: (text: string) => void;
  onSignIn?: (methodId: string) => void;
  onRetry?: () => void;
  onSignedIn?: () => void;
  // The session the sign-in card starts a terminal sign-in for.
  session?: string;
  messageActions?: {
    availability: "ready" | "running" | "closed";
    onRewind(uuid: string): void;
    onFork(uuid: string, text: string, rewind: boolean): void;
    busy: ReadonlySet<string>;
  };
};

const INITIAL_ITEMS = 40;

type Handlers = Pick<
  Props,
  "onRespond" | "onEdit" | "onSignIn" | "onRetry" | "onSignedIn" | "session" | "messageActions"
>;

const none = () => {};

function Attachments({ item }: { item: Extract<ChatItem, { kind: "user" }> }) {
  const all = [...(item.images ?? []), ...(item.files ?? [])];
  return all.length > 0 ? (
    <ul className="msg-attachments" aria-label="Attachments">
      {all.map((a, n) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a sent message's attachments never change
        <li key={n}>
          {"kind" in a ? (
            <Icon name={a.kind} />
          ) : a.previewDataUrl ? (
            <img src={a.previewDataUrl} alt="" />
          ) : (
            <Glyph name="image" />
          )}
          {a.name}
        </li>
      ))}
    </ul>
  ) : null;
}

// Thinking deltas leave the reply text alone, so they skip re-parsing it.
const Body = memo(function Body({ text, links }: { text: string; links: boolean }) {
  return <MarkdownText text={text} links={links} />;
});

const ItemView = memo(function ItemView({
  item,
  onRespond,
  onEdit,
  onSignIn = none,
  onRetry = none,
  onSignedIn,
  session,
  messageActions: actions,
}: Handlers & { item: ChatItem }) {
  switch (item.kind) {
    case "user": {
      const { uuid } = item;
      return (
        <div className="msg msg-user" data-role="user">
          <div className="msg-bubble">
            <div>{item.text}</div>
            <Attachments item={item} />
            {uuid && actions && (
              <Suspense>
                <MessageActions
                  availability={actions.availability}
                  busy={actions.busy.has(uuid)}
                  onRewind={() => actions.onRewind(uuid)}
                  onFork={(rewind) => actions.onFork(uuid, item.text, rewind)}
                />
              </Suspense>
            )}
          </div>
        </div>
      );
    }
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
      if (ev.kind === "permissionRequest")
        return (
          <Suspense
            fallback={
              <div className="card card-collapsed" role="status">
                Loading request…
              </div>
            }
          >
            <PermissionCard event={ev} {...common} />
          </Suspense>
        );
      if (ev.kind === "questionRequest")
        return (
          <Suspense
            fallback={
              <div className="card card-collapsed" role="status">
                Loading question…
              </div>
            }
          >
            <QuestionCard event={ev} {...common} />
          </Suspense>
        );
      return (
        <Suspense
          fallback={
            <div className="card card-collapsed" role="status">
              Loading plan…
            </div>
          }
        >
          <PlanCard event={ev} {...common} />
        </Suspense>
      );
    }
    case "blocked":
      return <BlockedPrompt prompt={item.prompt ?? ""} reason={item.reason} onEdit={onEdit} />;
    case "notice":
      return <Notice text={item.text} output={item.output} />;
    case "hooks":
      return (
        <Suspense
          fallback={
            <div className="msg msg-notice" role="status">
              Loading hooks…
            </div>
          }
        >
          <HooksItem entries={item.entries} more={item.more} />
        </Suspense>
      );
    case "plan":
      return <AgentPlanSlot entries={item.entries} />;
    case "signIn":
      return (
        <SignInSlot
          methods={item.methods}
          account={item.account}
          onSignIn={onSignIn}
          onRetry={onRetry}
          onSignedIn={onSignedIn}
          session={session}
        />
      );
  }
});

function Notice({ text, output }: { text: string; output?: string }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="msg msg-notice">
      {visibleLines(text)}
      {output !== undefined && (
        <>
          {" "}
          <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
            Show output
          </button>
          {open && <pre className="card-input">{visibleLines(output)}</pre>}
        </>
      )}
    </div>
  );
}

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

// Per row: its turn (from one of the owner's messages to the next) and whether the turn's action
// goes before it (its first tool row, 1) or after it (the turn's end, 2).
function turnsOf(rows: RenderRow[], session = ""): [string, number][] {
  const out: [string, number][] = [];
  let turn = 0;
  let tools = false;
  const end = () => {
    if (tools && out[out.length - 1][1] === 0) out[out.length - 1][1] = 2;
  };
  for (const row of rows) {
    const item = row.kind === "item" ? row.item : null;
    if (item?.kind === "user") {
      end();
      turn++;
      tools = false;
    }
    const first: boolean = !tools && (!item || item.kind === "tool");
    tools ||= first;
    out.push([`${session}:${turn}`, first ? 1 : 0]);
  }
  end();
  return out;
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
    case "signIn":
      return `s:${item.n}`;
    default:
      return `${item.kind}:${n}`;
  }
}

export function MessageList({
  items,
  onRespond,
  onEdit,
  onSignIn,
  onRetry,
  onSignedIn,
  session,
  messageActions: actions,
}: Props) {
  const rows = useMemo(() => groupItems(items), [items]);
  const turns = useMemo(() => turnsOf(rows, session), [rows, session]);
  return (
    <div className="message-list" role="log" aria-label="Messages">
      <Virtuoso
        data={rows}
        initialItemCount={Math.min(rows.length, INITIAL_ITEMS)}
        followOutput={(atBottom) => (atBottom ? "auto" : false)}
        computeItemKey={(n, row) => rowKey(row, n)}
        itemContent={(n, row) => {
          const [turn, at] = turns[n] ?? ["", 0];
          const fold = (
            <Suspense>
              <TurnFold turnKey={turn} />
            </Suspense>
          );
          return (
            <TurnKey.Provider value={turn}>
              <div className="chat-row">
                {at === 1 && fold}
                {row.kind === "readGroup" ? (
                  <ToolGroup items={row.items} />
                ) : (
                  <ItemView
                    item={row.item}
                    onRespond={onRespond}
                    onEdit={onEdit}
                    onSignIn={onSignIn}
                    onRetry={onRetry}
                    onSignedIn={onSignedIn}
                    session={session}
                    messageActions={row.item.kind === "user" ? actions : undefined}
                  />
                )}
                {at === 2 && fold}
              </div>
            </TurnKey.Provider>
          );
        }}
      />
    </div>
  );
}
