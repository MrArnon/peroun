import type { Notebook, NotebookCell, NotebookImage, NotebookOutput, SlideDeck } from "../api";

type Json = Record<string, unknown>;

const IMAGES = ["image/png", "image/jpeg", "image/gif", "image/svg+xml"] as const;
const joined = (s: unknown) => (Array.isArray(s) ? s.join("") : String(s ?? ""));
const ANSI = new RegExp(`${String.fromCharCode(27)}\\[[0-9;]*m`, "g");

function image(mediaType: NotebookImage["mediaType"], value: unknown): NotebookImage {
  const text = joined(value);
  return { mediaType, dataBase64: mediaType === "image/svg+xml" ? btoa(text) : text.trim() };
}

function output(o: Json): NotebookOutput {
  if (o.output_type === "stream") {
    const stream = o.name === "stderr" ? "stderr" : "stdout";
    return { kind: "text", stream, text: joined(o.text) };
  }
  if (o.output_type === "error") {
    const traceback = ((o.traceback as string[]) ?? []).map((l) => l.replace(ANSI, ""));
    return { kind: "error", name: String(o.ename), value: String(o.evalue), traceback };
  }
  const data = (o.data ?? {}) as Json;
  const pic = IMAGES.find((t) => t in data);
  if (pic) return { kind: "image", ...image(pic, data[pic]) };
  if ("text/html" in data) return { kind: "html", html: joined(data["text/html"]) };
  if ("text/markdown" in data) return { kind: "markdown", text: joined(data["text/markdown"]) };
  if ("text/plain" in data) return { kind: "text", stream: null, text: joined(data["text/plain"]) };
  return { kind: "omitted", mediaTypes: Object.keys(data) };
}

function cell(c: Json): NotebookCell {
  const source = joined(c.source);
  if (c.cell_type === "markdown") {
    const attached = (c.attachments ?? {}) as Record<string, Json>;
    const attachments: Record<string, NotebookImage> = {};
    for (const [name, data] of Object.entries(attached)) {
      const pic = IMAGES.find((t) => t in data);
      if (pic) attachments[name] = image(pic, data[pic]);
    }
    return { kind: "markdown", source, attachments };
  }
  if (c.cell_type === "code") {
    const executionCount = (c.execution_count as number | null) ?? null;
    return {
      kind: "code",
      source,
      executionCount,
      outputs: ((c.outputs as Json[]) ?? []).map(output),
    };
  }
  return { kind: "raw", source };
}

/** The bounded model the core reads from an nbformat 4 file. */
export function notebookOf(text: string): Notebook {
  const nb = JSON.parse(text) as Json;
  const spec = ((nb.metadata as Json)?.kernelspec ?? {}) as Json;
  const language = typeof spec.language === "string" ? spec.language : null;
  return { language, cells: ((nb.cells as Json[]) ?? []).map(cell), truncated: false };
}

/** The outline the core reads from the slide fixture; `thumbnail` is its package picture. */
export function deckOf(thumbnail: string): SlideDeck {
  return {
    thumbnail: { mediaType: "image/jpeg", dataBase64: thumbnail },
    truncated: false,
    slides: [
      {
        number: 1,
        hidden: false,
        title: "First slide",
        notes: null,
        blocks: [
          {
            kind: "text",
            paragraphs: [
              { level: 0, bullet: true, text: "Top point" },
              { level: 1, bullet: true, text: "Second level" },
              { level: 2, bullet: true, text: "Third level" },
              { level: 0, bullet: true, text: "Back to top" },
            ],
          },
        ],
      },
      {
        number: 2,
        hidden: true,
        title: "Hidden slide",
        notes: null,
        blocks: [
          {
            kind: "table",
            rows: [
              ["metric", "value"],
              ["alpha", "12"],
            ],
          },
        ],
      },
      {
        number: 3,
        hidden: false,
        title: "Third slide",
        notes: "Synthetic speaker notes.",
        blocks: [{ kind: "picture", name: "test card" }],
      },
    ],
  };
}
