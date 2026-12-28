import { type KeyboardEvent, useState } from "react";
import { COMMENT_MAX_CHARS } from "./limits";

type Props = {
  name: string;
  text: string;
  editing: boolean;
  // false when the list is full
  room: boolean;
  onAdd: (text: string) => void;
  onCancel: () => void;
};

export function CommentBox({ name, text: initial, editing, room, onAdd, onCancel }: Props) {
  const [text, setText] = useState(initial);
  const long = text.length > COMMENT_MAX_CHARS;
  const ok = text.trim() !== "" && !long && room;
  const add = () => ok && onAdd(text);
  const onKeyDown = (e: KeyboardEvent) => {
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      onCancel();
    } else if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      add();
    }
  };
  return (
    <form
      className="review-box"
      aria-label={`Comment on ${name}`}
      onSubmit={(e) => {
        e.preventDefault();
        add();
      }}
    >
      <textarea
        aria-label="Comment text"
        // biome-ignore lint/a11y/noAutofocus: the box opens to be written in
        autoFocus
        value={text}
        rows={3}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={onKeyDown}
      />
      <div className="review-box-actions">
        {long ? <span>At most {COMMENT_MAX_CHARS.toLocaleString("en-US")} characters</span> : null}
        <button type="button" title="⌘Enter, Ctrl+Enter" disabled={!ok} onClick={add}>
          {editing ? "Save" : "Add"}
        </button>
        <button type="button" title="Escape" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}
