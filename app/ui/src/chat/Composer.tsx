import {
  type FocusEvent,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { flushSync } from "react-dom";
import type {
  AgentMode,
  Attachment,
  ConfigOption,
  Feature,
  ModelOption,
  SlashCommand,
} from "../agent-types";
import { AgentOptionsSlot } from "../agents/AgentOptionsSlot";
import {
  attachmentAddPaths,
  attachmentAddTreePaths,
  attachmentPick,
  attachmentRemove,
  type FileMatch,
} from "../api";
import { visibleText, withMarks } from "../changes/visible";
import { COMPOSER_TIGHT_PX } from "../releaseLimits";
import { Icon, type IconName } from "../ui/icons";
import { attaching, loadAttaching } from "./attachments/load";
import { clearCount, clearPendingAttachments, usePendingAttachments } from "./attachments/pending";
import { useFileDrop } from "./attachments/useFileDrop";
import { ContextBar } from "./ContextBar";
import { clearDraft, useDraft } from "./drafts";
import "./composer-extras.css";
import { MentionList } from "./mentions/MentionList";
import { insertMention, mentionAt } from "./mentions/mentionToken";
import { useMentions } from "./mentions/useMentions";
import { nextIn, nextMode, shiftTabCycles } from "./modeCycle";
import { MAIN_MODES, MORE_MODES, type ModeOption, modeLabel } from "./modes";
import type { OutgoingMessage } from "./outgoing";
import { slashMatches } from "./slashMatch";
import { useTreeDrop } from "./treeDrop";
import { DEFAULT_ROW, effortName, modelName, NOT_REPORTED } from "./values";

type Command = Pick<SlashCommand, "name"> & Partial<SlashCommand>;

type Props = {
  sessionKey: string;
  /** Where the draft is kept across reloads; none before the session is known. */
  draftKey?: string;
  cwd?: string;
  disabled?: boolean;
  /** Full commands, or bare names as the agent's init message lists them. */
  slashCommands?: (Command | string)[];
  /** Called also while running; returning false keeps the text in the box. */
  // biome-ignore lint/suspicious/noConfusingVoidType: a handler may return nothing
  onSend: (m: OutgoingMessage) => boolean | void;
  /** Without `value` the box keeps its own text. */
  value?: string;
  onChange?: (text: string) => void;
  running?: boolean;
  onInterrupt?: () => void;
  /** The mode the agent reports, null while unknown; absent hides the permission modes. */
  mode?: string | null;
  modeFromSettings?: boolean;
  modeNote?: string;
  modeRefusals?: number;
  onSetMode?: (mode: string) => void;
  models?: ModelOption[];
  model?: string | null;
  effort?: string | null;
  onSetModel?: (model: string) => void;
  onSetEffort?: (level: string) => void;
  /** Where `models` comes from: the agent, the last list kept for it, or nothing yet. */
  modelsKnown?: "agent" | "last" | "none";
  /** Picks the agent has not taken yet. */
  pendingOptions?: Partial<Record<"mode" | "model" | "effort", true>>;
  /** The agent has not answered for a while since the session opened. */
  starting?: boolean;
  /** Another agent's own options, shown in its options menu. */
  agentOptions?: ConfigOption[];
  onSetOption?: (configId: string, value: string | boolean) => void;
  /** Another agent's own modes, shown instead of the permission modes. */
  agentModes?: { current: string | null; modes: AgentMode[] } | null;
  onSetAgentMode?: (modeId: string) => void;
  /** What the session can do; null or absent means everything. */
  features?: Feature[] | null;
  context?: { usedTokens: number; windowTokens: number | null } | null;
};

const bare = (c: string) => c.replace(/^\//, "");
const MAX_ROWS = 12;

const EDGE = 8;

const NOT_ATTACHED = "Could not attach that.";
const WAITS = "Applies when the agent is ready";
// The agent's own default mode, shown until a mode is known.
const DEFAULT_MODE_LABEL = "Default";
const NO_IMAGES = "This agent does not take images";

// Shown until the attaching chunk is in, and for good if it cannot load: what will be sent
// stays visible.
function ChipNames({ items }: { items: Attachment[] }) {
  return (
    <ul className="attachment-chips" aria-label="Attachments">
      {items.map((a) => (
        <li key={a.id} className="attachment-chip">
          <span className="attachment-name" title={a.name}>
            {a.name}
          </span>
        </li>
      ))}
    </ul>
  );
}

/** Shifts an open menu sideways so the chat pane does not cut it off. */
function useKeepInPane(menu: RefObject<HTMLElement | null>, shown: boolean) {
  useLayoutEffect(() => {
    const el = menu.current;
    if (!shown || !el) return;
    el.style.translate = "";
    const pane = el.closest(".chat-view")?.getBoundingClientRect();
    if (!pane) return;
    const box = el.getBoundingClientRect();
    const shift = Math.max(Math.min(0, pane.right - EDGE - box.right), pane.left + EDGE - box.left);
    if (shift) el.style.translate = `${shift}px 0`;
  }, [menu, shown]);
}

const keepFocus = (e: MouseEvent) => e.preventDefault();

const menuItems = (list: RefObject<HTMLElement | null>, role = '[role^="menuitem"]') => [
  ...(list.current?.querySelectorAll<HTMLElement>(role) ?? []),
];

/**
 * A pill and its menu: opening focuses the checked item, else the first; outside clicks and blur
 * close it; arrows walk its items in order.
 */
export function useMenu(disabled: boolean, onHide?: () => void) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const menuId = useId();
  const shown = open && !disabled;
  useKeepInPane(list, shown);
  const hide = () => {
    setOpen(false);
    onHide?.();
  };
  const close = (refocus: boolean) => {
    hide();
    if (refocus) pill.current?.focus();
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: it listens while the menu shows
  useEffect(() => {
    if (!shown) return;
    const items = menuItems(list);
    (items.find((i) => i.getAttribute("aria-checked") === "true") ?? items[0])?.focus();
    const onPointer = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) hide();
    };
    document.addEventListener("pointerdown", onPointer);
    return () => document.removeEventListener("pointerdown", onPointer);
  }, [shown]);
  const onMenuKey = (e: KeyboardEvent) => {
    const items = menuItems(list);
    const at = items.indexOf(document.activeElement as HTMLElement);
    const to = (
      { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: items.length - 1 } as Record<
        string,
        number
      >
    )[e.key];
    if (to !== undefined) {
      e.preventDefault();
      items[(to + items.length) % items.length]?.focus();
    } else if (e.key === "Enter") {
      e.preventDefault();
      items[at]?.click();
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close(true);
    } else if (e.key === "Tab") close(false);
  };
  const pillProps = {
    ref: pill,
    "aria-haspopup": "menu" as const,
    "aria-expanded": shown,
    "aria-controls": shown ? menuId : undefined,
    disabled,
    onMouseDown: keepFocus,
    // Rendered at once, so the menu is there even when the click runs inside a batched update.
    onClick: () => (shown ? close(false) : flushSync(() => setOpen(true))),
    onKeyDown: (e: KeyboardEvent) => {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        setOpen(true);
      }
    },
  };
  const listProps = {
    ref: list,
    id: menuId,
    className: "mode-list",
    onKeyDown: onMenuKey,
    // Keeps focus in the menu on click, where WebKit would otherwise blur it first.
    onMouseDown: keepFocus,
    onBlur: (e: FocusEvent) => {
      if (!root.current?.contains(e.relatedTarget as Node | null)) hide();
    },
  };
  return { root, list, shown, close, pillProps, listProps };
}

export function Composer({
  sessionKey,
  draftKey,
  cwd,
  disabled = false,
  slashCommands = [],
  onSend,
  value: shownValue,
  onChange: report,
  running = false,
  onInterrupt,
  mode,
  modeFromSettings = false,
  modeNote,
  modeRefusals,
  onSetMode,
  models = [],
  model = null,
  effort = null,
  onSetModel,
  onSetEffort,
  modelsKnown = "agent",
  pendingOptions,
  starting = false,
  agentOptions = [],
  onSetOption,
  agentModes,
  onSetAgentMode,
  features,
  context,
}: Props) {
  const takes = (f: Feature) => !features || features.includes(f);
  const agentList = agentModes?.modes.length && onSetAgentMode ? agentModes.modes : null;
  const agentMode = agentModes?.current ?? null;
  const agentName = (id: string | null) => agentList?.find((m) => m.id === id)?.name ?? null;
  const [ownValue, setOwnValue] = useState("");
  const value = shownValue ?? ownValue;
  const onChange = (text: string) => {
    if (shownValue === undefined) setOwnValue(text);
    report?.(text);
  };
  // Escape closes a list until the next edit: "/" the slash list, a token's key its mentions.
  const [closed, setClosed] = useState<string | null>(null);
  const [active, setActive] = useState(0);
  const listId = useId();
  const box = useRef<HTMLTextAreaElement>(null);
  const area = useRef<HTMLDivElement>(null);
  const [pending] = usePendingAttachments(sessionKey);
  const lost = useDraft(sessionKey, draftKey, value, onChange, pending.length > 0);
  const [status, setStatus] = useState("");
  const [modeSaid, setModeSaid] = useState("");
  // Quick presses go on from the mode asked for; a report or a refusal ends the wait.
  const askedMode = useRef<string | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a report or a refusal is the trigger
  useEffect(() => {
    askedMode.current = null;
  }, [mode, modeNote, modeRefusals, agentModes]);
  const [mod, setMod] = useState(attaching);
  // The call starts at once, while the code that files its result loads.
  const adding = (got: Promise<Attachment | Attachment[]>) => {
    const since = clearCount(sessionKey);
    let refused = "";
    const call = takes("images")
      ? got
      : got.then((g) =>
          [g].flat().filter((a) => {
            if (a.kind !== "image") return true;
            refused = NO_IMAGES;
            attachmentRemove(sessionKey, a.id).catch(() => {});
            return false;
          }),
        );
    call.catch(() => {});
    loadAttaching().then(
      (m) => m.add(sessionKey, call, (s) => setStatus(s || refused), since),
      () => {
        setStatus(NOT_ATTACHED);
        call.then(
          (got) => {
            for (const a of [got].flat()) attachmentRemove(sessionKey, a.id).catch(() => {});
          },
          () => {},
        );
      },
    );
  };
  const [dropping, glyph] = useFileDrop(area, (paths) =>
    adding(attachmentAddPaths(sessionKey, paths)),
  );
  useTreeDrop(area, {
    sessionKey,
    cwd,
    onAttach: (paths) => adding(attachmentAddTreePaths(sessionKey, paths)),
    onInsert: (text) => {
      const el = box.current;
      const start = el?.selectionStart ?? value.length;
      const end = el?.selectionEnd ?? start;
      const at = start + text.length;
      flushSync(() => onChange(value.slice(0, start) + text + value.slice(end)));
      el?.setSelectionRange(at, at);
    },
  });
  const word = value.startsWith("/") && !/\s/.test(value) ? value.slice(1) : null;
  const { shown: options, more } =
    word === null || closed === "/"
      ? { shown: [], more: 0 }
      : slashMatches(
          slashCommands.map((c) => (typeof c === "string" ? { name: c } : c)),
          word,
        );
  const open = options.length > 0;
  const [caret, setCaret] = useState<{ text: string; at: number } | null>(null);
  const token = !open && caret?.text === value ? mentionAt(value, caret.at) : null;
  const tokenKey = token && `${token.start}:${token.query}`;
  const { matches, truncated } = useMentions(cwd, token);
  const mentioning = token !== null && tokenKey !== closed && matches.length > 0;
  const count = open ? options.length : mentioning ? matches.length : 0;
  const current = Math.min(active, Math.max(count - 1, 0));
  const optionId = (n: number) => `${listId}-opt-${n}`;
  const rows = Math.min(MAX_ROWS, value.split("\n").length);
  const currentModel = models.find((m) => m.value === model);
  // From a kept list with no model known yet, every level the list offers.
  const efforts =
    currentModel?.effortLevels ??
    (modelsKnown === "last" && model === null
      ? [...new Set(models.flatMap((m) => m.effortLevels))]
      : []);
  const permissionModes = mode !== undefined && !!onSetMode;
  const waitSaid =
    permissionModes && pendingOptions?.mode
      ? `Mode: ${mode === null ? DEFAULT_MODE_LABEL : modeLabel(mode)}, applies when the agent is ready`
      : "";
  const shownModel = modelName(models, model);
  const effortMenu = efforts.length > 0 &&
    onSetEffort &&
    takes("effort") && {
      label: "Effort",
      value: effort,
      choices: efforts.map((level) => ({ value: level, label: effortName(level) })),
      onSelect: onSetEffort,
    };

  // `rows` does not count wrapped lines, so the box also follows its content height.
  const measure = () => {
    const el = box.current;
    if (!el?.clientWidth) return;
    el.style.height = "";
    if (el.scrollHeight > el.clientHeight) {
      el.style.height = `${el.scrollHeight + el.offsetHeight - el.clientHeight}px`;
    }
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: re-measure whenever the text changes
  useLayoutEffect(measure, [value]);
  const [tight, setTight] = useState(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: one observer for the box's life
  useEffect(() => {
    const el = box.current;
    const view = el?.closest(".chat-view");
    if (!el || typeof ResizeObserver === "undefined") return;
    // The box's width follows the view's below the composer's maximum width. Measuring again
    // after its own height change gives the same height, so this settles.
    const watch = new ResizeObserver(() => {
      measure();
      if (view) setTight(view.clientWidth < COMPOSER_TIGHT_PX);
    });
    watch.observe(el);
    return () => watch.disconnect();
  }, []);

  const accept = (c: Command) => {
    onChange(`/${bare(c.name)} `);
    setActive(0);
  };

  const track = (el: HTMLTextAreaElement) => setCaret({ text: el.value, at: el.selectionStart });

  const mention = (m: FileMatch) => {
    if (!token) return;
    const next = insertMention(value, token, m);
    setCaret({ text: next.text, at: next.caret });
    setActive(0);
    flushSync(() => onChange(next.text));
    box.current?.focus();
    box.current?.setSelectionRange(next.caret, next.caret);
  };

  // The chunk loads on first use, so a chat with nothing attached never fetches it.
  const has = pending.length > 0;
  useEffect(() => {
    if (has) loadAttaching().then(setMod, () => {});
  }, [has]);

  useEffect(() => {
    if (!disabled) return;
    clearPendingAttachments(sessionKey);
    // The session ended: a continue waiting for a limit's reset goes, and its text comes back.
    import("./limitContinue").then(
      (l) => l.cancelToBox(sessionKey),
      () => {},
    );
  }, [disabled, sessionKey]);

  const send = () => {
    const text = value.trim();
    if ((!text && !pending.length) || disabled) return;
    if (onSend({ text, attachments: pending }) === false) return;
    onChange("");
    if (draftKey) clearDraft(draftKey);
    clearPendingAttachments(sessionKey);
    setStatus("");
  };

  return (
    <div className="composer" data-mode={mode || undefined}>
      {open && (
        <div
          role="listbox"
          id={listId}
          aria-label="Slash commands"
          className="slash-list"
          onMouseDown={keepFocus}
        >
          {options.map((c, n) => (
            <div
              key={c.name}
              id={optionId(n)}
              role="option"
              aria-label={[`/${bare(c.name)}`, c.argumentHint, c.description]
                .filter(Boolean)
                .join(" ")}
              tabIndex={-1}
              aria-selected={n === current}
              onMouseDown={(e) => {
                e.preventDefault();
                accept(c);
              }}
              onKeyDown={() => {}}
            >
              <span className="slash-name">{`/${bare(c.name)}`}</span>
              {c.argumentHint && <span className="slash-hint"> {c.argumentHint}</span>}
              {c.description && <span className="slash-detail"> {c.description}</span>}
            </div>
          ))}
          {more > 0 && (
            // biome-ignore lint/a11y/useSemanticElements: a fieldset is not valid inside a listbox
            <div role="group" aria-label={`and ${more} more`} className="slash-more">
              {`and ${more} more`}
            </div>
          )}
        </div>
      )}
      {mentioning && (
        <MentionList
          id={listId}
          matches={matches}
          active={current}
          truncated={truncated}
          optionId={optionId}
          onPick={mention}
        />
      )}
      <div ref={area} className="composer-box" data-dropping={dropping || undefined}>
        {pending.length > 0 &&
          (mod ? (
            <mod.AttachmentChips
              sessionKey={sessionKey}
              items={pending}
              onEmpty={() => box.current?.focus()}
            />
          ) : (
            <ChipNames items={pending} />
          ))}
        {/* biome-ignore lint/a11y/useAriaPropsSupportedByRole: combobox state on the message box */}
        <textarea
          ref={box}
          aria-label="Message"
          aria-controls={count ? listId : undefined}
          aria-expanded={count > 0}
          aria-activedescendant={count ? optionId(current) : undefined}
          value={value}
          disabled={disabled}
          rows={rows}
          placeholder="Message the agent, / for commands"
          onPaste={(e) => {
            const files = [...(e.clipboardData?.files ?? [])];
            if (!files.length) return;
            e.preventDefault();
            const text = e.clipboardData.getData("text/plain");
            // Some systems put the files' own names in the text as well.
            const lines = text.trim().replace(/\s*[\r\n]\s*/g, "\n");
            if (text && lines !== files.map((f) => f.name).join("\n")) {
              document.execCommand?.("insertText", false, text);
            }
            if (!takes("images")) return setStatus(NO_IMAGES);
            loadAttaching().then(
              (m) => m.paste(sessionKey, files, setStatus),
              () => setStatus(NOT_ATTACHED),
            );
          }}
          onChange={(e) => {
            setClosed(null);
            setActive(0);
            track(e.target);
            onChange(e.target.value);
          }}
          onSelect={(e) => track(e.currentTarget)}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing || e.keyCode === 229) return;
            if (count) {
              // A modified Tab keeps its own meaning, such as switching the session tab.
              if (e.key === "Tab" && (e.shiftKey || e.ctrlKey || e.altKey || e.metaKey)) return;
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                setActive((current + (e.key === "ArrowDown" ? 1 : count - 1)) % count);
                return;
              }
              if ((e.key === "Enter" && !e.shiftKey) || e.key === "Tab") {
                e.preventDefault();
                if (open) accept(options[current]);
                else mention(matches[current]);
                return;
              }
              if (e.key === "Escape") {
                e.preventDefault();
                setClosed(tokenKey ?? "/");
                return;
              }
            }
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              send();
            }
            if (
              e.key === "Tab" &&
              e.shiftKey &&
              !e.ctrlKey &&
              !e.altKey &&
              !e.metaKey &&
              shiftTabCycles() &&
              !disabled
            ) {
              const set = agentList ? onSetAgentMode : mode && onSetMode;
              if (!set) return;
              e.preventDefault();
              const from = askedMode.current ?? (agentList ? agentMode : mode) ?? null;
              const next = agentList
                ? nextIn(
                    agentList.map((m) => m.id),
                    from,
                  )
                : nextMode(from);
              askedMode.current = next;
              set(next);
              setModeSaid(`Mode: ${agentList ? agentName(next) : modeLabel(next)}`);
            }
          }}
        />
        <div className="composer-toolbar">
          <button
            type="button"
            className="icon-button"
            aria-label="Attach files"
            title="Attach files"
            disabled={disabled}
            onClick={() => adding(attachmentPick(sessionKey))}
          >
            {glyph && <glyph.Paperclip />}
          </button>
          <div className="composer-pills">
            {agentList ? (
              <ChoiceMenu
                label="Mode"
                value={agentMode}
                valueLabel={agentName(agentMode)}
                title="Mode"
                choices={agentList.map((m) => ({
                  value: m.id,
                  label: m.name,
                  tip: m.description,
                }))}
                disabled={disabled}
                onSelect={onSetAgentMode as (id: string) => void}
              />
            ) : (
              permissionModes && (
                <ModeMenu
                  mode={mode ?? null}
                  fromSettings={modeFromSettings}
                  note={modeNote}
                  pending={pendingOptions?.mode === true}
                  disabled={disabled}
                  onSelect={onSetMode}
                />
              )
            )}
            {(models.length > 0 || modelsKnown === "none") && onSetModel && (
              <ChoiceMenu
                label="Model"
                value={model}
                valueLabel={shownModel}
                title={
                  shownModel === null
                    ? pendingOptions?.model
                      ? WAITS
                      : modelsKnown === "last"
                        ? "Model (last known list)"
                        : "The agent has not reported its model yet"
                    : `${modelsKnown === "last" ? "Model (last known list)" : "Model"}: ${visibleText(shownModel)}${
                        pendingOptions?.model
                          ? `. ${WAITS}`
                          : model === DEFAULT_ROW
                            ? ", your agent's default"
                            : ""
                      }`
                }
                empty="The agent has not listed its models yet"
                choices={models.map((m) =>
                  m.value === DEFAULT_ROW
                    ? {
                        value: m.value,
                        label: modelName(models, DEFAULT_ROW) ?? m.displayName,
                        detail: ["Your agent's default", m.description].filter(Boolean).join(" · "),
                      }
                    : { value: m.value, label: m.displayName, detail: m.description },
                )}
                disabled={disabled}
                onSelect={onSetModel}
                group={(tight && effortMenu) || undefined}
              />
            )}
            {effortMenu && (
              <ChoiceMenu
                {...effortMenu}
                valueLabel={effort ? effortName(effort) : null}
                title={
                  effort
                    ? `Effort: ${visibleText(effortName(effort))}${pendingOptions?.effort ? `. ${WAITS}` : ""}`
                    : pendingOptions?.effort
                      ? WAITS
                      : "The agent has not reported its effort level yet"
                }
                suffix="effort"
                disabled={disabled}
              />
            )}
            {agentOptions.length > 0 && onSetOption && (
              <AgentOptionsSlot options={agentOptions} onChange={onSetOption} disabled={disabled} />
            )}
          </div>
          {running && (
            <button
              type="button"
              className="composer-send composer-stop"
              aria-label="Interrupt"
              title="Stop"
              onClick={onInterrupt}
            >
              <Icon name="stop" />
            </button>
          )}
          <button
            type="button"
            className="composer-send"
            aria-label={running ? "Queue message" : "Send"}
            title={running ? "Queue message (Enter)" : "Send (Enter)"}
            disabled={disabled || (!value.trim() && !pending.length)}
            onClick={send}
          >
            <Icon name="send" />
          </button>
        </div>
      </div>
      <p className="composer-status" role="status">
        {status ||
          (lost ? "Attachments were not kept" : "") ||
          (starting ? "Starting the agent…" : "")}
      </p>
      <p className="visually-hidden" role="status">
        {waitSaid || modeSaid}
      </p>
      {context && typeof context.windowTokens === "number" && context.windowTokens > 0 && (
        <ContextBar usedTokens={context.usedTokens} windowTokens={context.windowTokens} />
      )}
    </div>
  );
}

const MODE_ICON: Record<string, IconName> = {
  plan: "mode-dot",
  auto: "mode-dot",
  bypassPermissions: "mode-dot",
  acceptEdits: "check",
};

function radioItem(
  value: string,
  current: string | null,
  close: (refocus: boolean) => void,
  onSelect: (value: string) => void,
  body: ReactNode,
  more?: object,
) {
  return (
    <button
      key={value}
      type="button"
      role="menuitemradio"
      aria-checked={value === current}
      tabIndex={-1}
      {...more}
      onClick={() => {
        close(true);
        if (value !== current) onSelect(value);
      }}
    >
      <Icon name="check" />
      {body}
    </button>
  );
}

type ModeMenuProps = {
  mode: string | null;
  fromSettings: boolean;
  note?: string;
  pending: boolean;
  disabled: boolean;
  onSelect: (mode: string) => void;
};

function ModeMenu({
  mode: known,
  fromSettings: settings,
  note,
  pending,
  disabled,
  onSelect,
}: ModeMenuProps) {
  const mode = known ?? "default";
  const fromSettings = settings && known !== null;
  const name = known === null ? DEFAULT_MODE_LABEL : modeLabel(mode);
  const [more, setMore] = useState(false);
  const { root, list, shown, close, pillProps, listProps } = useMenu(disabled, () =>
    setMore(false),
  );
  const noteId = useId();
  const sourceId = useId();
  const inMore = MORE_MODES.some((m) => m.value === mode);
  const moreShown = more || inMore;
  const icon = Object.hasOwn(MODE_ICON, mode) ? MODE_ICON[mode] : null;
  const label = `Mode: ${name}${fromSettings ? " (from your settings)" : ""}`;

  // Opening "More" moves focus to its first mode.
  useEffect(() => {
    if (more) menuItems(list, '[role="menuitemradio"]')[MAIN_MODES.length]?.focus();
  }, [more, list]);

  const radio = (m: ModeOption) => radioItem(m.value, mode, close, onSelect, m.label);

  return (
    <div className="mode-menu" ref={root}>
      <button
        {...pillProps}
        type="button"
        className="mode-pill permission-pill"
        aria-label={label}
        aria-describedby={note ? noteId : fromSettings ? sourceId : undefined}
        title={label + (pending ? `. ${WAITS}` : note ? `. ${note}` : "")}
      >
        {note && <Icon name="info" />}
        {icon && (
          <span className="mode-icon">
            <Icon name={icon} />
          </span>
        )}
        <span className="choice-value">{name}</span>
        <Icon name="chevron-down" />
      </button>
      {note && (
        <span id={noteId} className="visually-hidden">
          {note}
        </span>
      )}
      {fromSettings && !note && (
        <span id={sourceId} className="visually-hidden">
          From your agent settings
        </span>
      )}
      {shown && (
        <div {...listProps} role="menu" aria-label="Permission mode">
          {MAIN_MODES.map(radio)}
          <button
            type="button"
            role="menuitem"
            className="mode-more"
            aria-expanded={moreShown}
            tabIndex={-1}
            onClick={() => {
              if (!moreShown) setMore(true);
            }}
          >
            <Icon name={moreShown ? "chevron-down" : "chevron-right"} />
            More
          </button>
          {moreShown && MORE_MODES.map(radio)}
        </div>
      )}
    </div>
  );
}

type Choice = { value: string; label: string; detail?: string; tip?: string | null };

type ChoiceMenuProps = {
  label: string;
  value: string | null;
  /** Null while the agent has not reported a value: the pill then reads as its label. */
  valueLabel: string | null;
  title: string;
  /** Shown after the value only, so the pill reads on its own; the name already has the label. */
  suffix?: string;
  choices: Choice[];
  /** The menu's one disabled line when there are no choices. */
  empty?: string;
  disabled: boolean;
  onSelect: (value: string) => void;
  /** Another pill's choices, shown last as a group of their own. */
  group?: {
    label: string;
    value: string | null;
    choices: Choice[];
    onSelect: (value: string) => void;
  };
};

function ChoiceMenu({
  label,
  value,
  valueLabel,
  title,
  suffix,
  choices,
  empty,
  disabled,
  onSelect,
  group,
}: ChoiceMenuProps) {
  const { root, shown, close, pillProps, listProps } = useMenu(disabled);
  return (
    <div className="mode-menu" ref={root}>
      <button
        {...pillProps}
        type="button"
        className="mode-pill"
        aria-label={`${label}: ${withMarks(valueLabel ?? NOT_REPORTED)}`}
        title={
          title === label && valueLabel !== null ? `${label}: ${visibleText(valueLabel)}` : title
        }
      >
        <span className="choice-value">{visibleText(valueLabel ?? label)}</span>
        {suffix && valueLabel !== null && <span className="mode-source">{suffix}</span>}
        <Icon name="chevron-down" />
      </button>
      {shown && (
        <div {...listProps} role="menu" aria-label={label}>
          {choices.length === 0 && empty && (
            <button type="button" role="menuitem" aria-disabled="true" tabIndex={-1}>
              {empty}
            </button>
          )}
          {choices.map((c, n) =>
            radioItem(
              c.value,
              value,
              close,
              onSelect,
              <span className="choice-text">
                <span>{visibleText(c.label)}</span>
                {c.detail && (
                  <span id={`${listProps.id}-${n}`} className="choice-detail">
                    {visibleText(c.detail)}
                  </span>
                )}
              </span>,
              {
                "aria-label": withMarks(c.label),
                "aria-describedby": c.detail ? `${listProps.id}-${n}` : undefined,
                title: c.tip ? withMarks(c.tip) : undefined,
              },
            ),
          )}
          {group && (
            <fieldset aria-label={group.label}>
              {group.choices.map((c) =>
                // Picked again even when checked, since the agent may not have applied it yet.
                radioItem(c.value, null, close, group.onSelect, c.label, {
                  "aria-checked": c.value === group.value,
                }),
              )}
            </fieldset>
          )}
        </div>
      )}
    </div>
  );
}
