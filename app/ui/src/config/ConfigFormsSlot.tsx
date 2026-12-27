import { lazy, Suspense } from "react";
import type { ConfigOverview, FormRequest } from "./types";

export type ConfigFormsProps = {
  form: FormRequest;
  overview: ConfigOverview;
  onDone(saved: boolean): void;
};

const ConfigForms = lazy(() => import("./ConfigForms").then((m) => ({ default: m.ConfigForms })));

export function ConfigFormsSlot(props: ConfigFormsProps) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <ConfigForms {...props} />
    </Suspense>
  );
}
