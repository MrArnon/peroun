import { memo } from "react";
import type { ChangedFile, ChangeStatus } from "../api";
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
      {files.map((f) => {
        const [letter, word] = STATUS[f.status];
        return (
          <li key={f.path}>
            <button
              type="button"
              className="changes-row"
              aria-current={f.path === shown ? "true" : undefined}
              onClick={() => onShow(f.path)}
            >
              <span className={`changes-status changes-${f.status}`}>
                <span className="changes-letter">{letter}</span> {word}
              </span>
              <span className="changes-path">
                {f.oldPath ? (
                  <>
                    {visibleText(f.oldPath)} → {visibleText(f.path)}
                  </>
                ) : (
                  visibleText(f.path)
                )}
              </span>
              <Counts file={f} />
            </button>
          </li>
        );
      })}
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
