import {
  createContext,
  type ReactNode,
  type RefObject,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import Markdown, { type Components, type Options } from "react-markdown";
import { type ViewerFile, viewerClose } from "../../api";
import remarkGfmParse from "../../markdownGfm";
import type { OpenFile } from "../openFile";
import { CodeBlock } from "../tokens/CodeBlock";
import { languageFor } from "../tokens/languages";
import { viewerOpenRelative } from "../viewerApi";
import { RelativeImage } from "./RelativeImage";
import "./markdown.css";

type HNode = {
  type: string;
  tagName?: string;
  value?: string;
  properties?: Record<string, unknown>;
  children?: HNode[];
};

type Body = {
  base: ViewerFile | null;
  openFile: OpenFile;
  attachments?: Record<string, string>;
  root: RefObject<HTMLDivElement | null>;
};

const BodyContext = createContext<Body | null>(null);

const REFUSED_MS = 6000;
const SCHEME = /^[a-z][a-z0-9+.-]*:/i;
const HEADING = /^h[1-6]$/;

export function slug(heading: string): string {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, "")
    .replace(/ /g, "-");
}

export function decodePath(text: string): string {
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
}

/** A path for the core to resolve against the file, or null for anchors and addresses. */
export function relativePath(href: string | undefined): string | null {
  if (!href || href.startsWith("#") || href.startsWith("//") || SCHEME.test(href)) return null;
  const path = decodePath(href.replace(/#.*$/s, ""));
  return path === "" ? null : path;
}

const textOf = (n: HNode): string =>
  n.type === "text" ? (n.value ?? "") : (n.children ?? []).map(textOf).join("");

const rehypeSlugs = () => (tree: HNode) => {
  const seen = new Map<string, number>();
  const walk = (n: HNode) => {
    for (const c of n.children ?? []) {
      if (c.type === "element" && c.tagName && HEADING.test(c.tagName)) {
        if (c.properties?.id) continue;
        const s = slug(textOf(c));
        const count = seen.get(s) ?? 0;
        seen.set(s, count + 1);
        c.properties = { ...c.properties, id: count ? `${s}-${count}` : s };
      } else {
        walk(c);
      }
    }
  };
  walk(tree);
};

const Inert = ({ children, href }: { children?: ReactNode; href?: string }) => (
  <span className="link" title={href}>
    {children}
  </span>
);

type LinkAria = { "aria-label"?: string; "aria-describedby"?: string };

function FileButton({
  path,
  id,
  aria,
  children,
}: {
  path: string;
  id?: string;
  aria: LinkAria;
  children?: ReactNode;
}) {
  const body = useContext(BodyContext);
  const [refused, setRefused] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const open = async () => {
    if (!body?.base) return;
    try {
      const probe = await viewerOpenRelative(body.base.id, path);
      void viewerClose(probe.id).catch(() => {});
      setRefused(false);
      body.openFile(probe.path, {});
    } catch {
      setRefused(true);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setRefused(false), REFUSED_MS);
    }
  };
  return (
    <span className="md-file-link">
      <button type="button" className="md-link" id={id} {...aria} onClick={() => void open()}>
        {children}
      </button>
      {refused && (
        <span className="md-refused" role="status">
          Peroun cannot open this file here
        </span>
      )}
    </span>
  );
}

function AnchorButton({
  target,
  id,
  aria,
  children,
}: {
  target: string;
  id?: string;
  aria: LinkAria;
  children?: ReactNode;
}) {
  const body = useContext(BodyContext);
  const go = () => {
    const els = body?.root.current?.querySelectorAll("[id]") ?? [];
    Array.from(els)
      .find((el) => el.id === target)
      ?.scrollIntoView({ block: "start" });
  };
  return (
    <button type="button" className="md-link" id={id} {...aria} onClick={go}>
      {children}
    </button>
  );
}

function MdLink({
  href,
  id,
  children,
  "aria-label": label,
  "aria-describedby": describedBy,
}: LinkAria & { href?: string; id?: string; children?: ReactNode }) {
  const body = useContext(BodyContext);
  const aria: LinkAria = { "aria-label": label, "aria-describedby": describedBy };
  if (href?.startsWith("#") && href.length > 1) {
    return (
      <AnchorButton target={decodePath(href.slice(1))} id={id} aria={aria}>
        {children}
      </AnchorButton>
    );
  }
  const path = relativePath(href);
  if (path !== null && body?.base) {
    return (
      <FileButton path={path} id={id} aria={aria}>
        {children}
      </FileButton>
    );
  }
  return <Inert href={href}>{children}</Inert>;
}

const ATTACHMENT = "attachment:";
const DATA_IMAGE = /^data:image\//i;

function MdImage({ src, alt }: { src?: string | Blob; alt?: string }) {
  const body = useContext(BodyContext);
  const label = alt ?? "";
  const url = typeof src === "string" ? src : "";
  if (url.startsWith(ATTACHMENT)) {
    const data = body?.attachments?.[decodePath(url.slice(ATTACHMENT.length))];
    return data && DATA_IMAGE.test(data) ? (
      <img src={data} alt={label} />
    ) : (
      <span className="md-image-missing">{label}</span>
    );
  }
  const path = relativePath(url);
  if (path !== null) {
    return body?.base ? (
      <RelativeImage base={body.base} path={path} alt={label} />
    ) : (
      <span className="md-image-missing">{label}</span>
    );
  }
  return (
    <span className="md-image-missing">
      {label}
      <span className="md-image-note">Remote image not loaded</span>
    </span>
  );
}

function MdPre({ node, children }: { node?: unknown; children?: ReactNode }) {
  const code = (node as HNode | undefined)?.children?.find((c) => c.tagName === "code");
  if (!code) return <pre>{children}</pre>;
  const classes = code.properties?.className;
  const info = (Array.isArray(classes) ? classes.map(String) : [])
    .find((c) => c.startsWith("language-"))
    ?.slice("language-".length);
  const text = textOf(code).replace(/\r?\n$/, "");
  return <CodeBlock text={text} language={languageFor(info ?? null, text.split("\n", 1)[0])} />;
}

// unified's `Data` has no index signature, so the plugin's `this` type needs a cast.
const REMARK_PLUGINS = [remarkGfmParse] as NonNullable<Options["remarkPlugins"]>;
const REHYPE_PLUGINS = [rehypeSlugs] as NonNullable<Options["rehypePlugins"]>;
const COMPONENTS: Components = { a: MdLink, img: MdImage, pre: MdPre };
// Addresses only ever reach the components above, which never navigate or fetch them.
const keepUrl = (url: string) => url;

export function MarkdownBody({
  text,
  base,
  openFile,
  attachments,
}: {
  text: string;
  base: ViewerFile | null;
  openFile: OpenFile;
  attachments?: Record<string, string>;
}) {
  const root = useRef<HTMLDivElement>(null);
  return (
    <BodyContext.Provider value={{ base, openFile, attachments, root }}>
      <div className="markdown md-body" ref={root}>
        <Markdown
          remarkPlugins={REMARK_PLUGINS}
          rehypePlugins={REHYPE_PLUGINS}
          components={COMPONENTS}
          urlTransform={keepUrl}
        >
          {text}
        </Markdown>
      </div>
    </BodyContext.Provider>
  );
}
