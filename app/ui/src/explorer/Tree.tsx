import {
  Fragment,
  type KeyboardEvent,
  type MouseEvent,
  memo,
  type PointerEvent,
  type ReactNode,
  useEffect,
  useId,
  useRef,
} from "react";
import { hiddenCharacters, visibleText } from "../changes/visible";
import { Icon } from "../ui/icons";
import { WORDS } from "./marks";
import type { Item, Row } from "./rows";

const TYPE_AHEAD_MS = 500;

export type FileAct = "file" | "folder" | "rename" | "move" | "delete";

// With Alt the letter is read from its key's place: Option makes N a dead key on macOS.
function actOf(e: KeyboardEvent, mac: boolean): FileAct | null {
  const plain = !e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey;
  if (e.code === "KeyN" && e.altKey && !e.ctrlKey && e.metaKey === mac)
    return e.shiftKey ? "folder" : "file";
  if (e.key === "F2" && plain) return "rename";
  if (e.key === "Delete" && plain) return "delete";
  if (mac && e.key === "Backspace" && e.metaKey && !e.altKey && !e.ctrlKey && !e.shiftKey)
    return "delete";
  return null;
}

export function plainName(name: string): string {
  let out = name;
  for (const code of hiddenCharacters(name)) {
    out = out.replaceAll(String.fromCodePoint(Number.parseInt(code.slice(2), 16)), `<${code}>`);
  }
  return out;
}

function labelOf(it: Item): string {
  const parts = [plainName(it.name)];
  const { letter, ignored, changesInside } = it.mark;
  if (it.kind === "link") parts.push(it.inside ? "link" : "link outside the folder");
  if (letter) parts.push(`${letter} ${WORDS[letter]}`);
  if (ignored) parts.push("ignored");
  if (changesInside) parts.push("changes inside");
  if (it.notSaved) parts.push("not saved");
  return parts.join(", ");
}

type LineProps = { it: Item; index: number; selected: boolean; tabStop: boolean };

const KEYS = [
  "rel",
  "name",
  "kind",
  "inside",
  "ghost",
  "depth",
  "size",
  "pos",
  "open",
  "notSaved",
  "repo",
  "note",
];
const same = (a: LineProps, b: LineProps) =>
  a.index === b.index &&
  a.selected === b.selected &&
  a.tabStop === b.tabStop &&
  KEYS.every((k) => a.it[k as keyof Item] === b.it[k as keyof Item]) &&
  a.it.mark.letter === b.it.mark.letter &&
  a.it.mark.ignored === b.it.mark.ignored &&
  a.it.mark.changesInside === b.it.mark.changesInside;

const Line = memo(function Line({ it, index, selected, tabStop }: LineProps) {
  const dim = it.mark.ignored || it.ghost || (it.kind === "link" && !it.inside);
  const described = useId();
  return (
    <div
      role="treeitem"
      data-index={index}
      aria-label={labelOf(it)}
      aria-describedby={it.repo ? described : undefined}
      aria-level={it.depth}
      aria-setsize={it.size}
      aria-posinset={it.pos}
      aria-expanded={it.open ?? undefined}
      aria-selected={selected}
      tabIndex={tabStop ? 0 : -1}
      className={`explorer-item${dim ? " explorer-dim" : ""}`}
      style={{ paddingInlineStart: `${it.depth - 1}em` }}
    >
      <span className="explorer-twisty" data-twisty aria-hidden="true">
        {it.open === null ? "" : it.open ? "▾" : "▸"}
      </span>
      {it.repo && (
        <span className="explorer-repo">
          <Icon name="branch" />
        </span>
      )}
      <span className={`explorer-name${it.ghost ? " explorer-struck" : ""}`}>
        {visibleText(it.name)}
      </span>
      {it.repo && (
        <span id={described} hidden>
          {it.note ? `Repository, ${it.note}` : "Repository"}
        </span>
      )}
      {it.note && (
        <span className="explorer-repo-note" aria-hidden="true">
          {it.note}
        </span>
      )}
      {it.kind === "link" && <span aria-hidden="true">↗</span>}
      {it.notSaved && (
        <span className="explorer-unsaved" aria-hidden="true">
          ●
        </span>
      )}
      {it.mark.changesInside && (
        <span className="explorer-inside" aria-hidden="true">
          •
        </span>
      )}
      {it.mark.letter && (
        <span className="explorer-letter" aria-hidden="true">
          {it.mark.letter}
        </span>
      )}
    </div>
  );
}, same);

type Props = {
  rows: Row[];
  selected: string | null;
  onSelect: (rel: string) => void;
  onToggle: (rel: string, open: boolean) => void;
  onOpen: (it: Item) => void;
  onMenu: (it: Item, at: { x: number; y: number }) => void;
  onRetry: (rel: string) => void;
  // `held` stays true until the press is released or cancelled.
  onPress?: (it: Item, press: globalThis.PointerEvent, held: () => boolean) => void;
  onAct?: (act: FileAct, it: Item) => void;
  mac?: boolean;
  // A name field in place of the row at `rel`, or after it (at the top for "").
  field?: { rel: string; replace: boolean; node: ReactNode } | null;
  // Focuses the item at `rel` once it is shown; a new `n` asks again.
  focus?: { rel: string; n: number } | null;
};

export function Tree(props: Props) {
  const { rows, selected, onSelect, onToggle, onOpen, onMenu, onRetry, onPress, field, focus } =
    props;
  const list = useRef<HTMLDivElement>(null);
  const press = useRef(0);
  const focusSelected = useRef(false);
  const typed = useRef({ text: "", at: 0 });
  const focused = useRef(0);
  const items = rows.filter((r): r is Item => r.type === "item");
  const current = items.findIndex((it) => it.rel === selected);

  useEffect(() => {
    if (!focusSelected.current) return;
    focusSelected.current = false;
    list.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
  });

  useEffect(() => {
    if (!focus || focus.n === focused.current) return;
    const i = items.findIndex((it) => it.rel === focus.rel);
    const el = list.current?.querySelector<HTMLElement>(`[data-index="${i}"]`);
    if (i < 0 || !el) return;
    focused.current = focus.n;
    el.focus();
  });

  const go = (i: number) => {
    const it = items[Math.max(0, Math.min(items.length - 1, i))];
    if (!it) return;
    focusSelected.current = true;
    onSelect(it.rel);
  };

  const activate = (it: Item) => {
    if (it.open !== null) onToggle(it.rel, !it.open);
    else if (it.kind === "file") onOpen(it);
  };

  const menuAt = (it: Item) => {
    const el = list.current?.querySelector(`[aria-selected="true"]`);
    const box = el?.getBoundingClientRect();
    onMenu(it, { x: box?.left ?? 0, y: box?.bottom ?? 0 });
  };

  const typeAhead = (key: string) => {
    const now = Date.now();
    const t = typed.current;
    t.text = now - t.at > TYPE_AHEAD_MS ? key : t.text + key;
    t.at = now;
    const text = t.text.toLowerCase();
    const from = t.text.length === 1 ? current + 1 : Math.max(current, 0);
    for (let n = 0; n < items.length; n++) {
      const i = (from + n) % items.length;
      if (items[i].name.toLowerCase().startsWith(text)) return go(i);
    }
  };

  // The owner's own input wins over a focus request still waiting for its row.
  const drop = () => {
    if (focus) focused.current = focus.n;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    drop();
    const it = items[current] as Item | undefined;
    const k = e.key;
    const fileAct = it && props.onAct ? actOf(e, props.mac ?? false) : null;
    if (fileAct && it) props.onAct?.(fileAct, it);
    else if (k === "ArrowDown") go(current + 1);
    else if (k === "ArrowUp") go(current < 0 ? 0 : current - 1);
    else if (k === "Home") go(0);
    else if (k === "End") go(items.length - 1);
    else if (k === "ArrowRight") {
      if (!it) go(0);
      else if (it.open === false) onToggle(it.rel, true);
      else if (it.open && items[current + 1]?.parent === it.rel) go(current + 1);
    } else if (k === "ArrowLeft") {
      if (it?.open) onToggle(it.rel, false);
      else if (it?.parent != null) go(items.findIndex((p) => p.rel === it.parent));
    } else if (k === "Enter") {
      if (it) activate(it);
    } else if (k === "ContextMenu" || (k === "F10" && e.shiftKey)) {
      if (it) menuAt(it);
    } else if (k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && k !== " ") {
      typeAhead(k);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };

  let index = -1;
  const itemOf = (e: MouseEvent | PointerEvent) => {
    const el = (e.target as Element).closest<HTMLElement>("[data-index]");
    return el ? items[Number(el.dataset.index)] : undefined;
  };

  return (
    <div
      ref={list}
      role="tree"
      aria-label="Files"
      className="explorer-tree"
      onKeyDown={onKeyDown}
      onPointerDown={(e) => {
        drop();
        const it = itemOf(e);
        if (e.button !== 0 || !it || !onPress) return;
        const n = ++press.current;
        // Capture on the pressed element keeps the click's target, so the twisty still toggles.
        try {
          (e.target as Element).setPointerCapture(e.pointerId);
        } catch {}
        onPress(it, e.nativeEvent, () => press.current === n);
      }}
      onPointerUp={() => {
        press.current += 1;
      }}
      onPointerCancel={() => {
        press.current += 1;
      }}
      onClick={(e) => {
        const it = itemOf(e);
        if (!it) return;
        typed.current.text = "";
        onSelect(it.rel);
        if (it.open !== null && (e.target as Element).closest("[data-twisty]")) {
          onToggle(it.rel, !it.open);
        }
      }}
      onDoubleClick={(e) => {
        const it = itemOf(e);
        if (it) activate(it);
      }}
      onContextMenu={(e) => {
        const it = itemOf(e);
        if (!it) return;
        e.preventDefault();
        onSelect(it.rel);
        onMenu(it, { x: e.clientX, y: e.clientY });
      }}
    >
      {field?.rel === "" && !field.replace && field.node}
      {rows.map((r) => {
        if (r.type === "item") {
          index += 1;
          const stop = current < 0 ? index === 0 : index === current;
          const line = (
            <Line key={r.key} it={r} index={index} selected={index === current} tabStop={stop} />
          );
          if (field?.rel !== r.rel) return line;
          return (
            <Fragment key={r.key}>
              {!field.replace && line}
              {field.node}
            </Fragment>
          );
        }
        return (
          <div
            key={r.key}
            role="none"
            className={`explorer-extra explorer-${r.type}`}
            style={{ paddingInlineStart: `${r.depth - 1 + 1.25}em` }}
          >
            {r.text}
            {r.type === "error" && (
              <button type="button" onClick={() => onRetry(r.rel)}>
                Retry
              </button>
            )}
          </div>
        );
      })}
    </div>
  );
}
