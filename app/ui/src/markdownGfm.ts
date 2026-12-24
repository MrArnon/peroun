import { gfmFromMarkdown } from "mdast-util-gfm";
import { gfm } from "micromark-extension-gfm";

// Markdown here is only ever parsed, so the serializer half of the usual GFM plugin stays out of the bundle.
export default function remarkGfmParse(this: {
  data(): Record<string, unknown[] | undefined>;
}): void {
  const data = this.data();
  const micromark = data.micromarkExtensions ?? [];
  const fromMarkdown = data.fromMarkdownExtensions ?? [];
  data.micromarkExtensions = micromark;
  data.fromMarkdownExtensions = fromMarkdown;
  micromark.push(gfm());
  fromMarkdown.push(gfmFromMarkdown());
}
