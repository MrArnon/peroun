import { lazy, Suspense } from "react";
import type { QueryTool, TableInfo } from "../../../api";

export type SqlBarSlotProps = {
  info: TableInfo;
  tool: QueryTool;
  onResult: (r: TableInfo | null) => void;
};

const SqlBar = lazy(() => import("./SqlBar"));

export function SqlBarSlot(props: SqlBarSlotProps) {
  return (
    <Suspense fallback={null}>
      <SqlBar {...props} />
    </Suspense>
  );
}

export default SqlBarSlot;
