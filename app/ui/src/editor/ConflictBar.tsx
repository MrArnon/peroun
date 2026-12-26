type Props =
  | { kind: "changed"; onShow: () => void; onReload: () => void; onKeep: () => void }
  | { kind: "gone"; onCopy: () => void; onClose: () => void };

// The file on disk is no longer the text the editor was opened with.
export function ConflictBar(props: Props) {
  if (props.kind === "gone") {
    return (
      <div className="editor-bar" role="alert">
        <span>The file was moved or deleted</span>
        <button type="button" onClick={props.onCopy}>
          Copy text
        </button>
        <button type="button" onClick={props.onClose}>
          Close
        </button>
      </div>
    );
  }
  return (
    <div className="editor-bar" role="alert">
      <span>The file changed on disk</span>
      <button type="button" onClick={props.onShow}>
        Show changes
      </button>
      <button type="button" onClick={props.onReload}>
        Reload
      </button>
      <button type="button" onClick={props.onKeep}>
        Keep mine
      </button>
    </div>
  );
}
