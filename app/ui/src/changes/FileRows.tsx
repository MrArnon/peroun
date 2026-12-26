import { memo, type ReactNode } from "react";
import type { ChangedFile, ChangeStatus } from "../api";
import type { SideRow } from "./sides";
import { visibleText } from "./visible";

const STATUS: Record<ChangeStatus, [string, string]> = {
  added: ["A", "Added"],
  modified: ["M", "Modified"],
  deleted: ["D", "Deleted"],
  renamed: ["R", "Renamed"],
  untracked: ["U", "Untracked"],
  typeChanged: ["T", "Type changed"],
};

function Counts({ file }: { file: ChangedFile }) {
  if (file.binary) return <span className="changes-counts">Binary</span>;
  if (file.additions === null && file.deletions === null) return null;
  return (
    <span className="changes-counts">
      <span className="changes-plus">{`+${file.additions ?? 0}`}</span>{" "}
      <span className="changes-minus">{`−${file.deletions ?? 0}`}</span>
    </span>
  );
}

function Row({
  path,
  oldPath,
  kind,
  shown,
  onShow,
  children,
}: {
  path: string;
  oldPath: string | null;
  kind: ChangeStatus | "conflicted";
  shown: string | null;
  onShow: (path: string) => void;
  children?: ReactNode;
}) {
  const [letter, word] = kind === "conflicted" ? [null, "In conflict"] : STATUS[kind];
  return (
    <li>
      <button
        type="button"
        className="changes-row"
        aria-current={path === shown ? "true" : undefined}
        onClick={() => onShow(path)}
      >
        <span className={`changes-status changes-${kind}`}>
          {letter && <span className="changes-letter">{letter}</span>} {word}
        </span>
        <span className="changes-path">
          {oldPath ? (
            <>
              {visibleText(oldPath)} → {visibleText(path)}
            </>
          ) : (
            visibleText(path)
          )}
        </span>
        {children}
      </button>
    </li>
  );
}

export const FileRows = memo(function FileRows({
  files,
  shown,
  onShow,
}: {
  files: ChangedFile[];
  shown: string | null;
  onShow: (path: string) => void;
}) {
  return (
    <ul className="changes-files">
      {files.map((f) => (
        <Row key={f.path} path={f.path} oldPath={f.oldPath} kind={f.status} {...{ shown, onShow }}>
          <Counts file={f} />
        </Row>
      ))}
    </ul>
  );
});

export const SideRows = memo(function SideRows({
  rows,
  shown,
  onShow,
}: {
  rows: SideRow[];
  shown: string | null;
  onShow: (path: string) => void;
}) {
  return (
    <ul className="changes-files">
      {rows.map((r) => (
        <Row key={r.path} path={r.path} oldPath={r.oldPath} kind={r.mark} {...{ shown, onShow }} />
      ))}
    </ul>
  );
});

export function PathList({ title, paths }: { title?: string; paths: string[] }) {
  if (paths.length === 0) return null;
  return (
    <div className="changes-group">
      {title && <h3 className="changes-group-title">{title}</h3>}
      <ul className="changes-paths">
        {paths.map((p) => (
          <li key={p} className="changes-path">
            {visibleText(p)}
          </li>
        ))}
      </ul>
    </div>
  );
}
