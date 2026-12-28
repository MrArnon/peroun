import { createContext, useContext } from "react";
import type { NotebookImage, NotebookOutput } from "../../api";
import { SandboxFrame } from "../frame/SandboxFrame";
import { MarkdownBody } from "../markdown/MarkdownBody";
import type { OpenFile } from "../openFile";
import { AnsiLines, AnsiText } from "./AnsiText";
import { Widget } from "./Widget";

// The outputs and widgets of a cell that may mount a frame; null allows every one.
export const FramesContext = createContext<Set<object> | null>(null);

export const OMITTED = <p className="nb-omitted">1 output omitted</p>;

export const dataUrl = (image: NotebookImage) =>
  `data:${image.mediaType};base64,${image.dataBase64}`;

export function Output({ output, openFile }: { output: NotebookOutput; openFile: OpenFile }) {
  const frames = useContext(FramesContext);
  switch (output.kind) {
    case "text": {
      const text = output.spans ? <AnsiText spans={output.spans} /> : output.text;
      return output.stream === "stderr" ? (
        <pre className="nb-text nb-stderr">
          <span className="visually-hidden">stderr </span>
          {text}
        </pre>
      ) : (
        <pre className="nb-text">{text}</pre>
      );
    }
    case "image":
      // biome-ignore lint/a11y/noRedundantAlt: the spec names the output "Output image"
      return <img className="nb-image" src={dataUrl(output)} alt="Output image" />;
    case "html":
      if (frames && !frames.has(output)) return OMITTED;
      return <SandboxFrame html={output.html} title="HTML output" height={320} />;
    case "markdown":
      return <MarkdownBody text={output.text} base={null} openFile={openFile} />;
    case "error":
      return (
        <div className="nb-error">
          <p className="nb-error-head">{`${output.name}: ${output.value}`}</p>
          {output.traceback.length > 0 && (
            <pre>
              {output.tracebackSpans ? (
                <AnsiLines lines={output.tracebackSpans} />
              ) : (
                output.traceback.join("\n")
              )}
            </pre>
          )}
        </div>
      );
    case "omitted":
      return <p className="nb-omitted">{`Output not shown: ${output.mediaTypes.join(", ")}`}</p>;
    case "widget":
      return output.widget ? (
        <Widget node={output.widget} openFile={openFile} />
      ) : (
        <p className="nb-omitted">{`Widget not shown: ${output.reason ?? "no saved state"}`}</p>
      );
  }
}
