import { lazy, Suspense } from "react";
import type { ConfigOverview, HookRequest } from "./types";

export type HookEditorProps = {
  request: HookRequest;
  overview: ConfigOverview;
  onDone(saved: boolean): void;
};

const HookEditor = lazy(() => import("./HookEditor").then((m) => ({ default: m.HookEditor })));

export function HookEditorSlot(props: HookEditorProps) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <HookEditor {...props} />
    </Suspense>
  );
}
