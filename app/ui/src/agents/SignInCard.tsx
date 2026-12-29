import { lazy, Suspense, useId, useRef, useState } from "react";
import type { AuthMethod, TerminalOpened } from "../agent-types";
import { visibleText } from "../changes/visible";
import "./chat.css";

const AccountSignIn = lazy(() => import("../profiles/AccountSignIn"));

export default function SignInCard({
  methods,
  account,
  onSignIn,
  onRetry,
  onSignedIn,
}: {
  methods: AuthMethod[];
  // The connection whose account is not signed in; its panel stands in for the methods.
  account?: string;
  onSignIn(methodId: string): void;
  onRetry(): void;
  onSignedIn?: () => void;
  // A terminal method calls onSignInTerminal, or without it agentSignInTerminal(session, id).
  session?: string;
  onSignInTerminal?: (methodId: string) => Promise<TerminalOpened | null>;
}) {
  const id = useId();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const status = useRef<HTMLParagraphElement>(null);
  // The handler may return the call's promise; busy lasts until this card is replaced.
  const run = (call: () => void) => {
    // The clicked button turns disabled, so focus waits on the status line instead of the page.
    status.current?.focus();
    setBusy(true);
    setError("");
    Promise.resolve(call()).catch((e: unknown) => {
      setBusy(false);
      setError(`Request failed: ${e instanceof Error ? e.message : String(e)}`);
    });
  };
  if (account)
    return (
      <section className="card agent-sign-in" aria-labelledby={id}>
        <h3 id={id}>Sign in to the agent</h3>
        <Suspense fallback={<p role="status">Loading…</p>}>
          <AccountSignIn connection={account} place="card" onSignedIn={onSignedIn} />
        </Suspense>
      </section>
    );
  return (
    <section className="card agent-sign-in" aria-labelledby={id}>
      <h3 id={id}>Sign in to the agent</h3>
      <ul>
        {methods.map((m, n) => (
          <li key={m.id}>
            <span className="sign-in-name" id={`${id}-${n}`}>
              {visibleText(m.name)}
            </span>
            {m.description && <span className="sign-in-detail">{visibleText(m.description)}</span>}
            {!m.terminal && (
              <button
                type="button"
                aria-describedby={`${id}-${n}`}
                disabled={busy}
                onClick={() => run(() => onSignIn(m.id))}
              >
                Sign in
              </button>
            )}
          </li>
        ))}
      </ul>
      <p>Or sign in with the agent's own command in a terminal, then try again.</p>
      <button type="button" disabled={busy} onClick={() => run(onRetry)}>
        Try again
      </button>
      <p role="status" tabIndex={-1} ref={status}>
        {busy ? "Signing in…" : ""}
      </p>
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
