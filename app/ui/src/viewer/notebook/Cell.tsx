import type { NotebookCell, ViewerFile } from "../../api";
import { MarkdownBody } from "../markdown/MarkdownBody";
import type { OpenFile } from "../openFile";
import { CodeBlock } from "../tokens/CodeBlock";
import { dataUrl, Output } from "./Output";

const KIND = { markdown: "Markdown", code: "Code", raw: "Raw" } as const;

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
          <div className="nb-outputs">
            {cell.outputs.map((output, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: outputs have no identity of their own
              <Output key={i} output={output} openFile={openFile} />
            ))}
          </div>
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
