import { lazy, type ReactNode, Suspense, useContext, useSyncExternalStore } from "react";
import Markdown, { type Options } from "react-markdown";
import { FILE_URL, FileLink, LinkRoot, linkSpans, MAX_LINKS_PER_MESSAGE } from "./chat/FileLink";

type InertProps = { children?: ReactNode; href?: string; alt?: string };

// Links and images from agent output never navigate or fetch anything.
const Inert = ({ children, href, alt }: InertProps) => (
  <span className="link" title={href}>
    {children ?? alt}
  </span>
);

const TargetLink = lazy(() => import("./chat/targetLink"));

type AnchorProps = InertProps & { "data-path-ref"?: string; "data-target"?: string };

// A path-like word as written, or a link target that may name a file, which loads its own code.
const Anchor = ({ children, href, "data-path-ref": ref, "data-target": target }: AnchorProps) =>
  ref ? (
    <FileLink text={ref} />
  ) : target ? (
    <Suspense fallback={children}>
      <TargetLink href={target}>{children}</TargetLink>
    </Suspense>
  ) : (
    <Inert href={href}>{children}</Inert>
  );

type HNode = {
  type: string;
  tagName?: string;
  value?: string;
  properties?: Record<string, unknown>;
  children?: HNode[];
};

const SKIP = new Set(["pre", "a"]);

function split(value: string, budget: { left: number }): HNode[] {
  const out: HNode[] = [];
  let at = 0;
  for (const t of linkSpans(value)) {
    if (budget.left <= 0) break;
    budget.left--;
    if (t.start > at) out.push({ type: "text", value: value.slice(at, t.start) });
    out.push({
      type: "element",
      tagName: "a",
      // A URL is decoded where it is shown, so it goes the way of a link target.
      properties: { [FILE_URL.test(t.text) ? "dataTarget" : "dataPathRef"]: t.text },
      children: [{ type: "text", value: t.text }],
    });
    at = t.end;
  }
  if (at < value.length) out.push({ type: "text", value: value.slice(at) });
  return out;
}

function mark(node: HNode, budget: { left: number }) {
  if (!node.children || (node.tagName && SKIP.has(node.tagName))) return;
  node.children = node.children.flatMap((child) => {
    if (child.type === "text" && child.value && budget.left > 0) return split(child.value, budget);
    if (child.tagName === "a" && budget.left-- <= 0) child.properties = {};
    mark(child, budget);
    return [child];
  });
}

// Wraps path-like words of the rendered text, never the source, so Markdown stays inert.
const rehypePathRefs = () => (tree: HNode) => {
  mark(tree, { left: MAX_LINKS_PER_MESSAGE });
};

type MNode = { type: string; url: string; data?: object; children?: MNode[] };

// A target that may name a file (no scheme, or `file:`; a drive or a line number is none) is kept
// as written: the renderer's filter drops `file:` and drive letters, and escapes `\` and spaces.
const walk = (n: MNode) => {
  if (n.type === "link" && !/^(?!file:)[a-z][\w+.-]+:\D/i.test(n.url)) {
    n.data = { hProperties: { dataTarget: n.url } };
  }
  n.children?.forEach(walk);
};
const rawTargets = () => walk;

type Plugins = NonNullable<Options["remarkPlugins"]>;

// The syntax extensions (tables, task lists) load after the first paint; replies shown before
// they land are parsed again.
let plugins: Plugins = [];
let asked = false;
const heard = new Set<() => void>();
const subscribe = (cb: () => void) => {
  heard.add(cb);
  if (!asked) {
    asked = true;
    import("./markdownGfm").then(
      // unified's `Data` has no index signature, so the plugin's `this` type needs a cast.
      (m) => {
        plugins = [m.default] as Plugins;
        for (const f of [...heard]) f();
      },
      () => {
        asked = false;
      },
    );
  }
  return () => {
    heard.delete(cb);
  };
};
const current = () => plugins;

/** `links` is off while the text still streams, so half-written paths are never resolved. */
export function MarkdownText({ text, links = true }: { text: string; links?: boolean }) {
  const root = useContext(LinkRoot);
  const linked = links && root !== undefined;
  const remark = useSyncExternalStore(subscribe, current);
  return (
    <Markdown
      remarkPlugins={[rawTargets, ...remark]}
      rehypePlugins={linked ? [rehypePathRefs] : []}
      components={{ a: linked ? Anchor : Inert, img: Inert }}
    >
      {text}
    </Markdown>
  );
}
