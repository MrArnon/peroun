import { lazy, Suspense } from "react";
import type { AuthMethod } from "../agent-types";

const SignInCard = lazy(() => import("./SignInCard"));

export function SignInSlot(props: {
  methods: AuthMethod[];
  onSignIn(methodId: string): void;
  onRetry(): void;
}) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <SignInCard {...props} />
    </Suspense>
  );
}
