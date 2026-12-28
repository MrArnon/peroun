import { Suspense, useEffect, useId, useState } from "react";
import { SandboxFrame } from "../frame/SandboxFrame";
import { VIEWS } from "../kinds";
import type { KindViewProps } from "../types";
import { viewerText } from "../viewerApi";
import { type Inlined, inlinePage, type Skip } from "./inline";
import { WITH_FILES, WITHOUT_FILES } from "./limits";
import "./html.css";

// Kept for the window: a page opened later starts the way the last one was left.
let withFilesNow = true;

const REASONS: [Skip, string][] = [
  ["outside", "outside the folder"],
  ["large", "too large"],
  ["missing", "not found"],
];
const NONE: Inlined = {
  html: null,
  loaded: 0,
  skipped: { outside: [], large: [], missing: [] },
  tooLarge: false,
};
const files = (n: number) => `${n} ${n === 1 ? "file" : "files"}`;

function readError(e: unknown): string {
  if (typeof e === "string") return e;
  return e instanceof Error ? e.message : "Peroun cannot read this file";
}

function Counts({ result }: { result: Inlined }) {
  const id = useId();
  return (
    <>
      {result.loaded > 0 && <span className="html-count">{files(result.loaded)} loaded</span>}
      {REASONS.map(([why, label]) => {
        const names = result.skipped[why];
        if (names.length === 0) return null;
        return (
          <span key={why} className="html-count-group">
            <span
              className="html-count"
              title={names.join("\n")}
              // biome-ignore lint/a11y/noNoninteractiveTabindex: focus shows the names to the keyboard
              tabIndex={0}
              aria-describedby={`${id}-${why}`}
            >
              {files(names.length)} not loaded ({label})
            </span>
            <span id={`${id}-${why}`} className="visually-hidden">
              {names.join(", ")}
            </span>
          </span>
        );
      })}
      {result.tooLarge && <span className="html-count">Too large to show with its files</span>}
    </>
  );
}

export function HtmlView(props: KindViewProps) {
  const { file, reloadKey } = props;
  const [page, setPage] = useState<{ text: string } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [source, setSource] = useState(false);
  const [withFiles, setWithFiles] = useState(withFilesNow);
  const [result, setResult] = useState<{ of: { text: string }; inlined: Inlined } | null>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey reads the file again
  useEffect(() => {
    let live = true;
    viewerText(file.id).then(
      (t) => {
        if (!live) return;
        setPage({ text: t.text });
        setError(null);
      },
      (e) => live && setError(readError(e)),
    );
    return () => {
      live = false;
    };
  }, [file.id, reloadKey]);

  // Each read of the page reads its files again; the last result stays until the new one is ready.
  useEffect(() => {
    if (!withFiles) setResult(null);
    if (!withFiles || page === null) return;
    let live = true;
    inlinePage(page.text, file.id, file.relative).then(
      (r) => live && setResult({ of: page, inlined: r }),
      () => live && setResult({ of: page, inlined: NONE }),
    );
    return () => {
      live = false;
    };
  }, [page, withFiles, file.id, file.relative]);

  const toggle = () => {
    withFilesNow = !withFiles;
    setWithFiles(withFilesNow);
  };
  const Code = VIEWS.code;
  const html = withFiles && result?.inlined.html ? result.inlined.html : page?.text;
  const current = result !== null && result.of === page;
  return (
    <div className="html-view">
      <div className="html-toolbar">
        {!source && withFiles && result && current && <Counts result={result.inlined} />}
        {!source && withFiles && page && !current && (
          <span className="html-count">Loading files…</span>
        )}
        {!source && (
          <button type="button" onClick={toggle}>
            {withFiles ? WITHOUT_FILES : WITH_FILES}
          </button>
        )}
        <button type="button" aria-pressed={source} onClick={() => setSource((s) => !s)}>
          Source
        </button>
      </div>
      {source ? (
        <Suspense fallback={<p role="status">Loading…</p>}>
          <Code {...props} />
        </Suspense>
      ) : (
        <div className="html-frame">
          {error !== null && <p role="alert">{error}</p>}
          {html !== undefined && <SandboxFrame html={html} title={file.name} />}
        </div>
      )}
    </div>
  );
}

export default HtmlView;
