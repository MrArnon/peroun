import {
  type KeyboardEvent,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { flushSync } from "react-dom";
import type { Attachment, ModelOption, SlashCommand } from "../agent-types";
import { attachmentAddImage, attachmentAddPaths, attachmentPick, attachmentRemove } from "../api";
import { Icon } from "../ui/icons";
import { AttachmentChips } from "./attachments/AttachmentChips";
import {
  clearPendingAttachments,
  MAX_ATTACHMENTS,
  pendingAttachments,
  usePendingAttachments,
} from "./attachments/pending";
import { readAsBase64 } from "./attachments/readImage";
import { useFileDrop } from "./attachments/useFileDrop";
import { ContextBar } from "./ContextBar";
import "./composer-extras.css";
import { Glyph } from "./glyphs";
import { MAIN_MODES, MORE_MODES, type ModeOption, modeLabel } from "./modes";
import type { OutgoingMessage } from "./outgoing";
import { DEFAULT_ROW, effortName, modelName, NOT_REPORTED } from "./values";

type Props = {
  sessionKey: string;
  cwd?: string;
  disabled?: boolean;
  slashCommands?: SlashCommand[];
  /** Called also while running; returning false keeps the text in the box. */
  // biome-ignore lint/suspicious/noConfusingVoidType: a handler may return nothing
  onSend: (m: OutgoingMessage) => boolean | void;
  /** Without `value` the box keeps its own text. */
  value?: string;
  onChange?: (text: string) => void;
  running?: boolean;
  onInterrupt?: () => void;
  /** The mode the agent reports; the pill stays hidden until it is known. */
  mode?: string | null;
  modeFromSettings?: boolean;
  modeNote?: string;
  onSetMode?: (mode: string) => void;
  models?: ModelOption[];
  model?: string | null;
  effort?: string | null;
  onSetModel?: (model: string) => void;
  onSetEffort?: (level: string) => void;
  context?: { usedTokens: number; windowTokens: number | null } | null;
};

const bare = (c: string) => c.replace(/^\//, "");
const MAX_ROWS = 12;

const EDGE = 8;

const TOO_MANY = "Up to 10 attachments a message.";
const REFUSALS = new Set([
  "Images up to 5 MB.",
  "Images up to 8000 pixels a side.",
  "PNG, JPEG, GIF or WebP only.",
  TOO_MANY,
  "Too many attachments are waiting in this session.",
  "This file name cannot be attached.",
  "Drop the files again.",
  "The file is no longer there.",
  "An attachment is no longer available.",
]);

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

export function Composer({
  sessionKey,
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
  onSetMode,
  models = [],
  model = null,
  effort = null,
  onSetModel,
  onSetEffort,
  context,
}: Props) {
  const [ownValue, setOwnValue] = useState("");
  const value = shownValue ?? ownValue;
  const onChange = (text: string) => {
    if (shownValue === undefined) setOwnValue(text);
    report?.(text);
  };
  const [dismissed, setDismissed] = useState(false);
  const [active, setActive] = useState(0);
  const listId = useId();
  const box = useRef<HTMLTextAreaElement>(null);
  const [pending, setPending] = usePendingAttachments(sessionKey);
  const [status, setStatus] = useState("");
  const dropping = useFileDrop(box, (paths) => add(() => attachmentAddPaths(sessionKey, paths)));
  const word = value.startsWith("/") && !/\s/.test(value) ? value.slice(1) : null;
  const options =
    word === null || dismissed ? [] : slashCommands.filter((c) => bare(c.name).startsWith(word));
  const open = options.length > 0;
  const current = Math.min(active, Math.max(options.length - 1, 0));
  const optionId = (n: number) => `${listId}-opt-${n}`;
  const rows = Math.min(MAX_ROWS, value.split("\n").length);
  const currentModel = models.find((m) => m.value === model);
  const efforts = currentModel?.effortLevels ?? [];
  const shownModel = modelName(models, model);

  // `rows` does not count wrapped lines, so the box also follows its content height.
  // biome-ignore lint/correctness/useExhaustiveDependencies: re-measure whenever the text changes
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    el.style.height = "";
    if (el.scrollHeight > el.clientHeight) {
      el.style.height = `${el.scrollHeight + el.offsetHeight - el.clientHeight}px`;
    }
  }, [value]);

  const accept = (c: SlashCommand) => {
    onChange(`/${bare(c.name)} `);
    setActive(0);
  };

  useEffect(() => {
    if (disabled) clearPendingAttachments(sessionKey);
  }, [disabled, sessionKey]);

  const add = async (load: () => Promise<Attachment | Attachment[]>) => {
    try {
      const got = ([] as Attachment[]).concat(await load());
      const now = pendingAttachments(sessionKey);
      const room = Math.max(0, MAX_ATTACHMENTS - now.length);
      setPending([...now, ...got.slice(0, room)]);
      for (const a of got.slice(room)) attachmentRemove(sessionKey, a.id).catch(() => {});
      setStatus(got.length > room ? TOO_MANY : "");
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setStatus(REFUSALS.has(msg) ? msg : "Could not attach that.");
    }
  };

  const send = () => {
    const text = value.trim();
    if ((!text && !pending.length) || disabled) return;
    if (onSend({ text, attachments: pending }) === false) return;
    onChange("");
    setPending([]);
    setStatus("");
  };

  return (
    <div className="composer">
      {open && (
        <div role="listbox" id={listId} aria-label="Slash commands" className="slash-list">
          {options.map((c, n) => (
            <div
              key={c.name}
              id={optionId(n)}
              role="option"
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
        </div>
      )}
      <div className="composer-box" data-dropping={dropping || undefined}>
        <AttachmentChips
          items={pending}
          onRemove={(a) => {
            setPending(pending.filter((p) => p.id !== a.id));
            attachmentRemove(sessionKey, a.id).catch(() => {});
          }}
        />
        {/* biome-ignore lint/a11y/useAriaPropsSupportedByRole: combobox state on the message box */}
        <textarea
          ref={box}
          aria-label="Message"
          aria-controls={open ? listId : undefined}
          aria-expanded={open}
          aria-activedescendant={open ? optionId(current) : undefined}
          value={value}
          disabled={disabled}
          rows={rows}
          placeholder="Message the agent, / for commands"
          onPaste={(e) => {
            const files = [...(e.clipboardData?.files ?? [])];
            if (!files.length) return;
            e.preventDefault();
            for (const f of files) {
              add(async () =>
                attachmentAddImage(sessionKey, f.type, await readAsBase64(f), f.name),
              );
            }
          }}
          onChange={(e) => {
            setDismissed(false);
            setActive(0);
            onChange(e.target.value);
          }}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing || e.keyCode === 229) return;
            if (open) {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                const step = e.key === "ArrowDown" ? 1 : options.length - 1;
                setActive((current + step) % options.length);
                return;
              }
              if ((e.key === "Enter" && !e.shiftKey) || e.key === "Tab") {
                e.preventDefault();
                accept(options[current]);
                return;
              }
              if (e.key === "Escape") {
                e.preventDefault();
                setDismissed(true);
                return;
              }
            }
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              send();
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
            onClick={() => add(() => attachmentPick(sessionKey))}
          >
            <Glyph name="paperclip" />
          </button>
          {mode && onSetMode && (
            <ModeMenu
              mode={mode}
              fromSettings={modeFromSettings}
              note={modeNote}
              disabled={disabled}
              onSelect={onSetMode}
            />
          )}
          {models.length > 0 && onSetModel && (
            <ChoiceMenu
              label="Model"
              value={model}
              valueLabel={shownModel}
              title={
                shownModel === null
                  ? "The agent has not reported its model yet"
                  : model === DEFAULT_ROW
                    ? "Model, your agent's default"
                    : "Model"
              }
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
            />
          )}
          {efforts.length > 0 && onSetEffort && (
            <ChoiceMenu
              label="Effort"
              value={effort}
              valueLabel={effort ? effortName(effort) : null}
              title={effort ? "Effort" : "The agent has not reported its effort level yet"}
              suffix="effort"
              choices={efforts.map((level) => ({ value: level, label: effortName(level) }))}
              disabled={disabled}
              onSelect={onSetEffort}
            />
          )}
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
        {status}
      </p>
      {context && typeof context.windowTokens === "number" && context.windowTokens > 0 && (
        <ContextBar usedTokens={context.usedTokens} windowTokens={context.windowTokens} />
      )}
    </div>
  );
}

type ModeMenuProps = {
  mode: string;
  fromSettings: boolean;
  note?: string;
  disabled: boolean;
  onSelect: (mode: string) => void;
};

const MORE = "\u0000more";

function ModeMenu({ mode, fromSettings, note, disabled, onSelect }: ModeMenuProps) {
  const [open, setOpen] = useState(false);
  const [more, setMore] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const items = useRef(new Map<string, HTMLButtonElement>());
  const focusNext = useRef<string | null>(null);
  const menuId = useId();
  const noteId = useId();
  const sourceId = useId();
  const shown = open && !disabled;
  const inMore = MORE_MODES.some((m) => m.value === mode);
  const moreShown = more || inMore;
  const label = `Mode: ${modeLabel(mode)}${fromSettings ? " (from your settings)" : ""}`;
  useKeepInPane(list, shown);

  const close = (refocus: boolean) => {
    setOpen(false);
    setMore(false);
    if (refocus) pill.current?.focus();
  };

  useEffect(() => {
    if (!shown) return;
    const onPointer = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) {
        setOpen(false);
        setMore(false);
      }
    };
    document.addEventListener("pointerdown", onPointer);
    return () => document.removeEventListener("pointerdown", onPointer);
  }, [shown]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: focus moves only when the menu opens or grows
  useEffect(() => {
    if (!shown) return;
    const target = focusNext.current ?? mode;
    focusNext.current = null;
    (items.current.get(target) ?? items.current.get(MAIN_MODES[0].value))?.focus();
  }, [shown, moreShown]);

  const ordered = () =>
    [...MAIN_MODES.map((m) => m.value), MORE, ...(moreShown ? MORE_MODES.map((m) => m.value) : [])]
      .map((v) => items.current.get(v))
      .filter((i): i is HTMLButtonElement => i !== undefined);

  const onMenuKey = (e: KeyboardEvent) => {
    const list = ordered();
    const at = list.indexOf(document.activeElement as HTMLButtonElement);
    const move = (n: number) => {
      e.preventDefault();
      list[(n + list.length) % list.length]?.focus();
    };
    if (e.key === "ArrowDown") move(at + 1);
    else if (e.key === "ArrowUp") move(at - 1);
    else if (e.key === "Home") move(0);
    else if (e.key === "End") move(list.length - 1);
    else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close(true);
    } else if (e.key === "Tab") close(false);
  };

  const keep = (value: string) => (el: HTMLButtonElement | null) => {
    if (el) items.current.set(value, el);
    else items.current.delete(value);
  };

  const radio = (m: ModeOption) => (
    <button
      key={m.value}
      ref={keep(m.value)}
      type="button"
      role="menuitemradio"
      aria-checked={m.value === mode}
      tabIndex={-1}
      onClick={() => {
        close(true);
        if (m.value !== mode) onSelect(m.value);
      }}
    >
      <Icon name="check" />
      {m.label}
    </button>
  );

  return (
    <div className="mode-menu" ref={root}>
      <button
        ref={pill}
        type="button"
        className="mode-pill"
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={shown}
        aria-controls={shown ? menuId : undefined}
        aria-describedby={note ? noteId : fromSettings ? sourceId : undefined}
        title={
          note ?? (fromSettings ? "Permission mode, from your agent settings" : "Permission mode")
        }
        disabled={disabled}
        onMouseDown={(e) => e.preventDefault()}
        // Rendered at once, so the menu is there even when the click runs inside a batched update.
        onClick={() => (shown ? close(false) : flushSync(() => setOpen(true)))}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            setOpen(true);
          }
        }}
      >
        {note && <Icon name="info" />}
        <span>{modeLabel(mode)}</span>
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
        <div
          ref={list}
          id={menuId}
          role="menu"
          aria-label="Permission mode"
          className="mode-list"
          onKeyDown={onMenuKey}
          // Keeps focus in the menu on click, where WebKit would otherwise blur it first.
          onMouseDown={(e) => e.preventDefault()}
          onBlur={(e) => {
            if (!root.current?.contains(e.relatedTarget as Node | null)) {
              setOpen(false);
              setMore(false);
            }
          }}
        >
          {MAIN_MODES.map(radio)}
          <button
            ref={keep(MORE)}
            type="button"
            role="menuitem"
            className="mode-more"
            aria-expanded={moreShown}
            tabIndex={-1}
            onClick={() => {
              if (moreShown) return;
              focusNext.current = MORE_MODES[0].value;
              setMore(true);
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

type Choice = { value: string; label: string; detail?: string };

type ChoiceMenuProps = {
  label: string;
  value: string | null;
  /** Null while the agent has not reported a value: the pill then reads as its label. */
  valueLabel: string | null;
  title: string;
  /** Shown after the value only, so the pill reads on its own; the name already has the label. */
  suffix?: string;
  choices: Choice[];
  disabled: boolean;
  onSelect: (value: string) => void;
};

function ChoiceMenu({
  label,
  value,
  valueLabel,
  title,
  suffix,
  choices,
  disabled,
  onSelect,
}: ChoiceMenuProps) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const menuId = useId();
  const shown = open && !disabled;
  useKeepInPane(list, shown);

  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) pill.current?.focus();
  };

  useEffect(() => {
    if (!shown) return;
    const onPointer = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", onPointer);
    return () => document.removeEventListener("pointerdown", onPointer);
  }, [shown]);

  useEffect(() => {
    if (!shown) return;
    const items = [
      ...(list.current?.querySelectorAll<HTMLElement>('[role="menuitemradio"]') ?? []),
    ];
    (items.find((i) => i.getAttribute("aria-checked") === "true") ?? items[0])?.focus();
  }, [shown]);

  const onMenuKey = (e: KeyboardEvent) => {
    const items = [
      ...(list.current?.querySelectorAll<HTMLElement>('[role="menuitemradio"]') ?? []),
    ];
    const at = items.indexOf(document.activeElement as HTMLElement);
    const move = (n: number) => {
      e.preventDefault();
      items[(n + items.length) % items.length]?.focus();
    };
    if (e.key === "ArrowDown") move(at + 1);
    else if (e.key === "ArrowUp") move(at - 1);
    else if (e.key === "Home") move(0);
    else if (e.key === "End") move(items.length - 1);
    else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close(true);
    } else if (e.key === "Tab") close(false);
  };

  return (
    <div className="mode-menu" ref={root}>
      <button
        ref={pill}
        type="button"
        className="mode-pill"
        aria-label={`${label}: ${valueLabel ?? NOT_REPORTED}`}
        aria-haspopup="menu"
        aria-expanded={shown}
        aria-controls={shown ? menuId : undefined}
        title={title}
        disabled={disabled}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => (shown ? close(false) : flushSync(() => setOpen(true)))}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            setOpen(true);
          }
        }}
      >
        <span className="choice-value">{valueLabel ?? label}</span>
        {suffix && valueLabel !== null && <span className="mode-source">{suffix}</span>}
        <Icon name="chevron-down" />
      </button>
      {shown && (
        <div
          ref={list}
          id={menuId}
          role="menu"
          aria-label={label}
          className="mode-list"
          onKeyDown={onMenuKey}
          onMouseDown={(e) => e.preventDefault()}
          onBlur={(e) => {
            if (!root.current?.contains(e.relatedTarget as Node | null)) setOpen(false);
          }}
        >
          {choices.map((c, n) => (
            <button
              key={c.value}
              type="button"
              role="menuitemradio"
              aria-checked={c.value === value}
              aria-label={c.label}
              aria-describedby={c.detail ? `${menuId}-${n}` : undefined}
              tabIndex={-1}
              onClick={() => {
                close(true);
                if (c.value !== value) onSelect(c.value);
              }}
            >
              <Icon name="check" />
              <span className="choice-text">
                <span>{c.label}</span>
                {c.detail && (
                  <span id={`${menuId}-${n}`} className="choice-detail">
                    {c.detail}
                  </span>
                )}
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
