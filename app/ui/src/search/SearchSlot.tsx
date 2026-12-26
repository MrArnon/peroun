import { lazy, Suspense } from "react";
import type { OpenFile } from "../viewer/openFile";

export type SearchProps = { folder: string | null; openFile: OpenFile; visible: boolean };

const SearchPanel = lazy(() => import("./SearchPanel"));

export function SearchSlot(props: SearchProps) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <SearchPanel {...props} />
    </Suspense>
  );
}
