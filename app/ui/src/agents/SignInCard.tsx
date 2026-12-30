import { lazy, Suspense, useContext, useEffect, useId, useRef, useState } from "react";
import type { AuthMethod, TerminalOpened } from "../agent-types";
import { onPtyExit, type PtyExit } from "../api";
import { visibleText } from "../changes/visible";
import { TerminalOpener } from "../workspace/terminalOpener";
import "./chat.css";

const AccountSignIn = lazy(() => import("../profiles/AccountSignIn"));

export default function SignInCard({
  methods,
  account,
  onSignIn,
  onRetry,
  onSignedIn,
  session,
  onSignInTerminal,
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
  const { open } = useContext(TerminalOpener);
  const tab = useRef<string | null>(null);
  const exits = useRef<Promise<() => void> | null>(null);
  const exited = useRef<(p: PtyExit) => void>(() => {});
  useEffect(() => () => void exits.current?.then((u) => u()), []);
  const terminal =
    onSignInTerminal ??
    (session
      ? (m: string) => import("./agentsApi").then((a) => a.agentSignInTerminal(session, m))
      : null);
  const failed = (e: unknown) =>
    setError(`Request failed: ${e instanceof Error ? e.message : String(e)}`);
  // The handler may return the call's promise; busy lasts until this card is replaced.
  const run = (call: () => void) => {
    // The clicked button turns disabled, so focus waits on the status line instead of the page.
    status.current?.focus();
    setBusy(true);
    setError("");
    Promise.resolve(call()).catch((e: unknown) => {
      setBusy(false);
      failed(e);
    });
  };
  exited.current = (p) => {
    if (p.id !== tab.current) return;
    tab.current = null;
    setInTab(false);
    if (p.code === 0) run(onRetry);
    else setError(`Signing in did not finish (exit code ${p.code ?? "unknown"})`);
  };
  // One terminal sign-in at a time, so its tab's exit 0 is the one that restarts the session.
  const [inTab, setInTab] = useState(false);
  const held = inTab ? "Finish the sign-in in its terminal tab first" : null;
  const inTerminal = (call: (m: string) => Promise<TerminalOpened | null>, methodId: string) => {
    exits.current ??= onPtyExit((p) => exited.current(p)).catch(() => () => {});
    setError("");
    setInTab(true);
    call(methodId).then(
      (t) => {
        if (!t) return setInTab(false);
        tab.current = t.ptyId;
        open(t.ptyId, t.title);
      },
      (e) => {
        setInTab(false);
        failed(e);
      },
    );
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
            {m.terminal && terminal && (
              <button
                type="button"
                aria-label={`${visibleText(m.name)}: sign in in a terminal`}
                aria-disabled={held ? true : undefined}
                aria-description={held ?? undefined}
                title={held ?? undefined}
                onClick={() => !held && inTerminal(terminal, m.id)}
              >
                Sign in in a terminal
              </button>
            )}
          </li>
        ))}
      </ul>
      {!(terminal && methods.some((m) => m.terminal)) && (
        <p>Or sign in with the agent's own command in a terminal, then try again.</p>
      )}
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
