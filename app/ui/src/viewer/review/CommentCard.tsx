import { LINES_CHANGED } from "./limits";
import type { ReviewComment } from "./store";

type Props = {
  comment: ReviewComment;
  name: string;
  changed: boolean;
  onEdit: () => void;
  onDelete: () => void;
};

export function CommentCard({ comment, name, changed, onEdit, onDelete }: Props) {
  return (
    <li className="review-card" aria-label={`Comment on ${name}`}>
      <p className="review-card-text">{comment.text}</p>
      {changed ? <p className="review-card-note">{LINES_CHANGED}</p> : null}
      <div className="review-card-actions">
        <button type="button" onClick={onEdit}>
          Edit
        </button>
        <button type="button" onClick={onDelete}>
          Delete
        </button>
      </div>
    </li>
  );
}
