import { Suspense, useEffect, useState } from "react";
import { SandboxFrame } from "../frame/SandboxFrame";
import { VIEWS } from "../kinds";
import type { KindViewProps } from "../types";
import { viewerText } from "../viewerApi";
import "./html.css";

function readError(e: unknown): string {
  if (typeof e === "string") return e;
  return e instanceof Error ? e.message : "Peroun cannot read this file";
}

export function HtmlView(props: KindViewProps) {
  const { file, reloadKey } = props;
  const [html, setHtml] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [source, setSource] = useState(false);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey reads the file again
  useEffect(() => {
    let live = true;
    viewerText(file.id).then(
      (t) => {
        if (!live) return;
        setHtml(t.text);
        setError(null);
      },
      (e) => live && setError(readError(e)),
    );
    return () => {
      live = false;
    };
  }, [file.id, reloadKey]);

  const Code = VIEWS.code;
  return (
    <div className="html-view">
      <div className="html-toolbar">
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
          {html !== null && <SandboxFrame html={html} title={file.name} />}
        </div>
      )}
    </div>
  );
}

export default HtmlView;
