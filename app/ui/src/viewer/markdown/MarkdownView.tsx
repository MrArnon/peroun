import { Suspense, useEffect, useLayoutEffect, useRef, useState } from "react";
import { VIEWS } from "../kinds";
import { CodeBlock } from "../tokens/CodeBlock";
import { languageFor } from "../tokens/languages";
import type { KindViewProps } from "../types";
import { viewerText } from "../viewerApi";
import { splitFrontMatter } from "./frontMatter";
import { MarkdownBody } from "./MarkdownBody";
import { ImageQueueContext, ImageReload, makeImageQueue } from "./RelativeImage";

type Kept = { top: number; height: number; resized: boolean };

function readError(e: unknown): string {
  if (typeof e === "string") return e;
  return e instanceof Error ? e.message : "Peroun cannot read this file";
}

export function MarkdownView(props: KindViewProps) {
  const { file, reloadKey, openFile } = props;
  const [text, setText] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [source, setSource] = useState(false);
  const scroller = useRef<HTMLElement>(null);
  const shown = useRef<string | null>(null);
  const kept = useRef<Kept | null>(null);
  const [queue] = useState(makeImageQueue);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey reads the file again
  useEffect(() => {
    let live = true;
    viewerText(file.id).then(
      (t) => {
        if (!live) return;
        const el = scroller.current;
        const before = shown.current;
        if (el && before !== null && before !== t.text) {
          kept.current = {
            top: el.scrollTop,
            height: el.scrollHeight,
            resized: before.length !== t.text.length,
          };
        }
        shown.current = t.text;
        setText(t.text);
        setError(null);
      },
      (e) => live && setError(readError(e)),
    );
    return () => {
      live = false;
    };
  }, [file.id, reloadKey]);

  useLayoutEffect(() => {
    const el = scroller.current;
    const k = kept.current;
    kept.current = null;
    if (!el || !k || text === null) return;
    el.scrollTop = k.resized && k.height > 0 ? (k.top / k.height) * el.scrollHeight : k.top;
  }, [text]);

  const Code = VIEWS.code;
  const parts = text === null ? null : splitFrontMatter(text);
  return (
    <div className="md-view">
      <div className="md-toolbar">
        <button type="button" aria-pressed={source} onClick={() => setSource((s) => !s)}>
          Source
        </button>
      </div>
      {source ? (
        <Suspense fallback={<p role="status">Loading…</p>}>
          <Code {...props} />
        </Suspense>
      ) : (
        <section
          className="md-scroll"
          ref={scroller}
          aria-label={file.name}
          // biome-ignore lint/a11y/noNoninteractiveTabindex: the webview gives a scroll container no focus, so keys could not scroll it
          tabIndex={0}
        >
          {error !== null && <p role="alert">{error}</p>}
          {parts && parts.front !== null && (
            <div className="md-front">
              <CodeBlock text={parts.front} language={languageFor("yaml")} />
            </div>
          )}
          {parts && (
            <ImageQueueContext.Provider value={queue}>
              <ImageReload.Provider value={reloadKey}>
                <MarkdownBody text={parts.body} base={file} openFile={openFile} />
              </ImageReload.Provider>
            </ImageQueueContext.Provider>
          )}
        </section>
      )}
    </div>
  );
}

export default MarkdownView;
