import { withCsp } from "./srcdoc";

const FRAME = { display: "block", width: "100%", border: 0, background: "#fff" } as const;

// sandbox="" with no allow-* token: no scripts, no same-origin, no forms, no navigation.
export function SandboxFrame({
  html,
  title,
  height,
}: {
  html: string;
  title: string;
  height?: number;
}) {
  const frame = (
    <iframe
      sandbox=""
      referrerPolicy="no-referrer"
      title={title}
      srcDoc={withCsp(html)}
      height={height}
      style={{ ...FRAME, height: "100%" }}
    />
  );
  if (height === undefined) return frame;
  return (
    <div style={{ height, minHeight: 48, resize: "vertical", overflow: "hidden" }}>{frame}</div>
  );
}
