import { type ReactNode, useContext } from "react";
import { ReviewBar, useReview } from "../forms/review";
import type { Preview } from "../types";
import { OpenItem } from "./openItem";

type Props = { what: ReactNode; make(): Promise<Preview>; onDone(saved: boolean): void };

/** One change with no fields: its line, then the review; a created file opens once saved. */
export function ReviewDrill({ what, make, onDone }: Props) {
  const openItem = useContext(OpenItem);
  const review = useReview((saved, itemId) => {
    if (saved && itemId !== undefined) openItem(itemId);
    onDone(saved);
  });
  return (
    <div className="cfg-form">
      <p className="cfg-line">{what}</p>
      <ReviewBar review={review} disabled={false} onReview={() => review.run(make)} />
    </div>
  );
}
