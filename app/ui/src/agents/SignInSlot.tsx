import { lazy, Suspense } from "react";
import type { AuthMethod, TerminalOpened } from "../agent-types";

const SignInCard = lazy(() => import("./SignInCard"));

export function SignInSlot(props: {
  methods: AuthMethod[];
  account?: string;
  onSignIn(methodId: string): void;
  onRetry(): void;
  onSignedIn?: () => void;
  // A terminal method calls onSignInTerminal, or without it agentSignInTerminal(session, id).
  session?: string;
  onSignInTerminal?: (methodId: string) => Promise<TerminalOpened | null>;
}) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <SignInCard {...props} />
    </Suspense>
  );
}
