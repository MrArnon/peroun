import type { ReactNode } from "react";
import type { NotebookCell, ViewerFile } from "../../api";
import { MarkdownBody } from "../markdown/MarkdownBody";
import type { OpenFile } from "../openFile";
import { CodeBlock } from "../tokens/CodeBlock";
import { dataUrl, Output } from "./Output";

const KIND = { markdown: "Markdown", code: "Code", raw: "Raw" } as const;
// Each HTML output is a frame with its own document; a cell mounts no more than this.
export const MOST_FRAMES = 20;

type Props = {
  cell: NotebookCell;
  number: number;
  language: string | null;
  collapsed: boolean;
  file: ViewerFile;
  openFile: OpenFile;
};

function Body({ cell, language, collapsed, file, openFile }: Omit<Props, "number">) {
  if (cell.kind === "raw") return <pre className="nb-raw">{cell.source}</pre>;
  if (cell.kind === "markdown") {
    const attachments: Record<string, string> = {};
    for (const [name, image] of Object.entries(cell.attachments))
      attachments[name] = dataUrl(image);
    return (
      <MarkdownBody text={cell.source} base={file} openFile={openFile} attachments={attachments} />
    );
  }
  const count = cell.outputs.length;
  const shown: ReactNode[] = [];
  let frames = 0;
  let omitted = 0;
  let at = -1;
  cell.outputs.forEach((output, i) => {
    if (output.kind === "html" && ++frames > MOST_FRAMES) {
      omitted++;
      if (at < 0) at = shown.length;
      return;
    }
    // biome-ignore lint/suspicious/noArrayIndexKey: outputs have no identity of their own
    shown.push(<Output key={i} output={output} openFile={openFile} />);
  });
  if (omitted > 0)
    shown.splice(
      at,
      0,
      <p key="omitted" className="nb-omitted">
        {`${omitted} ${omitted === 1 ? "output" : "outputs"} omitted`}
      </p>,
    );
  return (
    <>
      <div className="nb-input">
        <span className="nb-count">{`In [${cell.executionCount ?? " "}]`}</span>
        <CodeBlock text={cell.source} language={language} />
      </div>
      {count > 0 &&
        (collapsed ? (
          <p className="nb-folded">{`${count} ${count === 1 ? "output" : "outputs"} hidden`}</p>
        ) : (
          <div className="nb-outputs">{shown}</div>
        ))}
    </>
  );
}

export function Cell(props: Props) {
  return (
    <article
      className={`nb-cell nb-${props.cell.kind}`}
      aria-label={`${KIND[props.cell.kind]} cell ${props.number}`}
    >
      <Body {...props} />
    </article>
  );
}
