import type { ReactNode } from "react";
import type { NotebookCell, NotebookOutput, ViewerFile, WidgetNode } from "../../api";
import { MarkdownBody } from "../markdown/MarkdownBody";
import type { OpenFile } from "../openFile";
import { CodeBlock } from "../tokens/CodeBlock";
import { dataUrl, FramesContext, Output } from "./Output";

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

// The outputs and HTML widgets nested in a widget, in the order they draw.
function framed(node: WidgetNode, take: (item: object) => void) {
  if (!node.shown) return;
  if (node.model === "Stack") {
    const child = node.children[node.selected[0] ?? 0];
    if (child) framed(child, take);
    return;
  }
  if (node.html !== null) take(node);
  for (const child of node.children) framed(child, take);
  for (const output of node.outputs) nested(output, take);
}

function nested(output: NotebookOutput, take: (item: object) => void) {
  if (output.kind === "html") take(output);
  else if (output.kind === "widget" && output.widget) framed(output.widget, take);
}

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
  let noted = false;
  const allowed = new Set<object>();
  const take = (item: object) => {
    if (++frames <= MOST_FRAMES) allowed.add(item);
  };
  cell.outputs.forEach((output, i) => {
    if (output.kind === "html") {
      take(output);
      if (frames > MOST_FRAMES) {
        omitted++;
        if (at < 0) at = shown.length;
        return;
      }
    }
    if (output.kind === "widget" && output.widget?.shown && !noted) {
      noted = true;
      shown.push(
        <p key="note" className="nb-w-note">
          Saved state; not interactive
        </p>,
      );
    }
    if (output.kind === "widget") nested(output, take);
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
          <FramesContext.Provider value={allowed}>
            <div className="nb-outputs">{shown}</div>
          </FramesContext.Provider>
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
