import { lazy, Suspense } from "react";
import type { AuthMethod } from "../agent-types";

const SignInCard = lazy(() => import("./SignInCard"));

export function SignInSlot(props: {
  methods: AuthMethod[];
  account?: string;
  onSignIn(methodId: string): void;
  onRetry(): void;
  onSignedIn?: () => void;
  onSignInTerminal?: (methodId: string) => void;
}) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <SignInCard {...props} />
    </Suspense>
  );
}
