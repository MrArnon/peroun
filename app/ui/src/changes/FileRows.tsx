import { type KeyboardEvent, memo, type ReactNode } from "react";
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

// A row's actions, which sit beside its show button.
export type RowActions = {
  render: (path: string) => ReactNode;
  onKey: (path: string, e: KeyboardEvent) => void;
  onMenu: (path: string, at: { x: number; y: number }) => void;
};

function Row({
  path,
  oldPath,
  kind,
  shown,
  onShow,
  actions,
  children,
}: {
  path: string;
  oldPath: string | null;
  kind: ChangeStatus | "conflicted";
  shown: string | null;
  onShow: (path: string) => void;
  actions?: RowActions;
  children?: ReactNode;
}) {
  const [letter, word] = kind === "conflicted" ? [null, "In conflict"] : STATUS[kind];
  return (
    <li className="changes-item">
      <button
        type="button"
        className="changes-row"
        data-path={path}
        aria-current={path === shown ? "true" : undefined}
        onClick={() => onShow(path)}
        onKeyDown={actions && ((e) => actions.onKey(path, e))}
        onContextMenu={
          actions &&
          ((e) => {
            e.preventDefault();
            actions.onMenu(path, { x: e.clientX, y: e.clientY });
          })
        }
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
      {actions && <span className="changes-acts">{actions.render(path)}</span>}
    </li>
  );
}

export const FileRows = memo(function FileRows({
  files,
  shown,
  onShow,
  actions,
}: {
  files: ChangedFile[];
  shown: string | null;
  onShow: (path: string) => void;
  actions?: RowActions;
}) {
  return (
    <ul className="changes-files">
      {files.map((f) => (
        <Row
          key={f.path}
          path={f.path}
          oldPath={f.oldPath}
          kind={f.status}
          {...{ shown, onShow, actions }}
        >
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
  actions,
}: {
  rows: SideRow[];
  shown: string | null;
  onShow: (path: string) => void;
  actions?: RowActions;
}) {
  return (
    <ul className="changes-files">
      {rows.map((r) => (
        <Row
          key={r.path}
          path={r.path}
          oldPath={r.oldPath}
          kind={r.mark}
          {...{ shown, onShow, actions }}
        />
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
