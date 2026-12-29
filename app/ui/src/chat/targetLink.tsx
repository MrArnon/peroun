import { type ReactNode, useContext, useEffect, useState } from "react";
import { FileLink, LinkRoot, resolveCached } from "./FileLink";
import { parseLinkTarget, targetRef } from "./links";

const ANCHORED = /^(?:[/\\~]|[a-z]:)/i;

function useOutside(cwd: string | undefined, path: string | undefined): boolean {
  const [outside, setOutside] = useState(false);
  useEffect(() => {
    setOutside(false);
    if (!cwd || !path || !ANCHORED.test(path)) return;
    let live = true;
    resolveCached(cwd, path).then((abs) => {
      if (live) setOutside(abs === null);
    });
    return () => {
      live = false;
    };
  }, [cwd, path]);
  return outside;
}

type Props = { href: string; children?: ReactNode };

/** A link target or a `file:` URL from a reply: a file link when it names a file Peroun may open. */
export default function TargetLink({ href, children }: Props) {
  const cwd = useContext(LinkRoot);
  const target = parseLinkTarget(href);
  const outside = useOutside(cwd, target?.path);
  if (!target) {
    return (
      <span className="link" title={href}>
        {children}
      </span>
    );
  }
  if (outside) {
    return (
      <span className="link">
        {children} <code>{target.path}</code> (outside your folders)
      </span>
    );
  }
  return (
    <span title={target.path}>
      <FileLink text={target.path} path={targetRef(target)}>
        {children}
      </FileLink>
    </span>
  );
}
