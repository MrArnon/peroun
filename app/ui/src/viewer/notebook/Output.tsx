import type { NotebookImage, NotebookOutput } from "../../api";
import { SandboxFrame } from "../frame/SandboxFrame";
import { MarkdownBody } from "../markdown/MarkdownBody";
import type { OpenFile } from "../openFile";

export const dataUrl = (image: NotebookImage) =>
  `data:${image.mediaType};base64,${image.dataBase64}`;

export function Output({ output, openFile }: { output: NotebookOutput; openFile: OpenFile }) {
  switch (output.kind) {
    case "text":
      return output.stream === "stderr" ? (
        <pre className="nb-text nb-stderr">
          <span className="visually-hidden">stderr </span>
          {output.text}
        </pre>
      ) : (
        <pre className="nb-text">{output.text}</pre>
      );
    case "image":
      // biome-ignore lint/a11y/noRedundantAlt: the spec names the output "Output image"
      return <img className="nb-image" src={dataUrl(output)} alt="Output image" />;
    case "html":
      return <SandboxFrame html={output.html} title="HTML output" height={320} />;
    case "markdown":
      return <MarkdownBody text={output.text} base={null} openFile={openFile} />;
    case "error":
      return (
        <div className="nb-error">
          <p className="nb-error-head">{`${output.name}: ${output.value}`}</p>
          {output.traceback.length > 0 && <pre>{output.traceback.join("\n")}</pre>}
        </div>
      );
    case "omitted":
      return <p className="nb-omitted">{`Output not shown: ${output.mediaTypes.join(", ")}`}</p>;
  }
}
