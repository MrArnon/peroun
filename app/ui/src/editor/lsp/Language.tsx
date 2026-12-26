import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { LanguageInfo, Target } from "../../api";
import { lspClose, lspLanguages, lspOutput, lspRestart, lspSetFolder } from "../editorApi";
import { ConsentBar, dismissed } from "./ConsentBar";
import { baseName, contexts } from "./context";
import { openTarget } from "./definition";
import { step } from "./diagnostics";
import { ServerItem } from "./ServerItem";
import { shown } from "./shown";
import { type LanguageProps, useLanguage } from "./useLanguage";
import "./lsp.css";

let cache: Promise<LanguageInfo[]> | null = null;
const languages = () =>
  (cache ??= lspLanguages().catch(() => {
    cache = null;
    return [];
  }));

function Targets(p: {
  targets: Target[];
  root: string;
  onOpen: (t: Target) => void;
  onClose: () => void;
}) {
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const id = useId();
  useEffect(() => list.current?.focus(), []);
  const n = p.targets.length;
  const rel = (path: string) => {
    const head = path.slice(0, p.root.length);
    // A drive letter's case may differ on Windows.
    const inRoot =
      head === p.root || (/^[a-z]:/i.test(head) && head.toLowerCase() === p.root.toLowerCase());
    return inRoot && /[\\/]/.test(path[p.root.length] ?? "") ? path.slice(p.root.length + 1) : path;
  };
  return (
    <div className="editor-line">
      <div
        ref={list}
        className="lsp-targets"
        role="listbox"
        aria-label="Definitions"
        tabIndex={0}
        aria-activedescendant={`${id}-${at}`}
        onKeyDown={(e) => {
          const move = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
          if (move) setAt((at + move + n) % n);
          else if (e.key === "Enter") p.onOpen(p.targets[at]);
          else if (e.key === "Escape") p.onClose();
          else return;
          e.preventDefault();
        }}
      >
        {p.targets.map((t, i) => (
          // biome-ignore lint/a11y/useKeyWithClickEvents: the listbox handles the keys
          <div
            key={`${t.path}:${t.range.start.line}:${t.range.start.character}`}
            id={`${id}-${i}`}
            role="option"
            tabIndex={-1}
            aria-selected={i === at}
            title={shown(rel(t.path))}
            onClick={() => p.onOpen(t)}
          >
            {shown(baseName(t.path))}, line {t.range.start.line + 1}
          </div>
        ))}
      </div>
    </div>
  );
}

function Output({ text, onClose }: { text: string | null; onClose: () => void }) {
  const close = useRef<HTMLButtonElement>(null);
  useEffect(() => close.current?.focus(), []);
  return (
    <div
      className="editor-dialog lsp-output"
      role="dialog"
      aria-modal="true"
      aria-label="Language server output"
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.stopPropagation();
        onClose();
      }}
    >
      <div className="editor-compare-head">
        <h2>Output</h2>
        <button ref={close} type="button" className="dialog-button" onClick={onClose}>
          Close
        </button>
      </div>
      <pre>{text == null ? "Loading…" : shown(text)}</pre>
    </div>
  );
}

export function Language(p: LanguageProps) {
  const lang = useLanguage(p);
  const { status } = lang;
  const [off, setOff] = useState(() => dismissed.has(status.folder));
  const [info, setInfo] = useState<LanguageInfo | null>(null);
  const [output, setOutput] = useState<string | null | undefined>(undefined);
  useEffect(() => {
    let alive = true;
    languages().then((all) => alive && setInfo(all?.find((l) => l.group === status.group) ?? null));
    return () => {
      alive = false;
    };
  }, [status.group]);
  if (status.state === "none") return null;

  const { view } = p;
  const back = () => view.focus();
  const turnOn = async () => {
    try {
      await lspSetFolder(status.folder, true);
    } catch {
      return;
    }
    p.reopen();
  };
  const restart = () => {
    lspRestart(lang.docId).then(
      (d) => {
        if (d.docId === lang.docId) return lang.setStatus(d.status);
        // A new id needs the whole text under it, which only an open sends.
        lspClose(d.docId).catch(() => {});
        p.reopen();
      },
      () => {},
    );
  };
  const showOutput = () => {
    setOutput(null);
    lspOutput(lang.docId).then(setOutput, (e) => setOutput(String(e)));
  };
  const open = (t: Target) => {
    lang.setTargets(null);
    const c = contexts.get(view);
    if (c) openTarget(view, c, t);
  };

  return (
    <>
      {status.state === "consent" && !off ? (
        <ConsentBar
          status={status}
          onOn={turnOn}
          onNo={() => {
            dismissed.add(status.folder);
            setOff(true);
          }}
        />
      ) : null}
      {lang.targets ? (
        <Targets
          targets={lang.targets}
          root={status.root}
          onOpen={open}
          onClose={() => {
            lang.setTargets(null);
            back();
          }}
        />
      ) : null}
      {output !== undefined ? (
        <Output
          text={output}
          onClose={() => {
            setOutput(undefined);
            back();
          }}
        />
      ) : null}
      {p.slot
        ? createPortal(
            <>
              {lang.counts ? (
                <button type="button" title="F8" onClick={() => step(view, 1) && back()}>
                  {lang.counts}
                </button>
              ) : null}
              <ServerItem
                status={status}
                name={info?.name ?? status.group}
                programs={info?.programs ?? []}
                offerOn={off}
                onOn={turnOn}
                onRestart={restart}
                onOutput={showOutput}
              />
              {lang.note ? <span>{lang.note}</span> : null}
            </>,
            p.slot,
          )
        : null}
    </>
  );
}
