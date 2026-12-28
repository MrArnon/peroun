import { Suspense, useEffect, useState } from "react";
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
const files = (n: number) => `${n} ${n === 1 ? "file" : "files"}`;

function readError(e: unknown): string {
  if (typeof e === "string") return e;
  return e instanceof Error ? e.message : "Peroun cannot read this file";
}

function Counts({ result }: { result: Inlined }) {
  return (
    <>
      {result.loaded > 0 && <span className="html-count">{files(result.loaded)} loaded</span>}
      {REASONS.map(([why, label]) => {
        const names = result.skipped[why];
        if (names.length === 0) return null;
        return (
          <span key={why} className="html-count" title={names.join("\n")}>
            {files(names.length)} not loaded ({label})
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
  const [result, setResult] = useState<Inlined | null>(null);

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
    inlinePage(page.text, file.id).then(
      (r) => live && setResult(r),
      () => live && setResult(null),
    );
    return () => {
      live = false;
    };
  }, [page, withFiles, file.id]);

  const toggle = () => {
    withFilesNow = !withFiles;
    setWithFiles(withFilesNow);
  };
  const Code = VIEWS.code;
  const html = withFiles && result?.html ? result.html : page?.text;
  return (
    <div className="html-view">
      <div className="html-toolbar">
        {!source && withFiles && result && <Counts result={result} />}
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
