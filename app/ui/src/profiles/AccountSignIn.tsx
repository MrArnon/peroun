// The default agent's account: its state line and "Sign in…" in Settings, the panel in the card.
import { useCallback, useContext, useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { AccountChoice, AccountSignInEvent, AccountStatus } from "../agent-types";
import { onPtyExit, type PtyExit, ptyList } from "../api";
import { type OpenTerminal, TerminalOpener } from "../workspace/terminalOpener";
import { raiseNotice } from "../workspace/toast/signal";
import { useModal } from "../workspace/useModal";
import {
  accountAuthStatus,
  accountSignIn,
  accountSignInCancel,
  accountSignInChoices,
  accountSignInOpen,
  accountSignInTerminal,
  accountSignOut,
  onAccountSignIn,
} from "./accountApi";
import "./account.css";

export type AccountSignInProps = {
  connection: string;
  place: "row" | "card";
  onSignedIn?: () => void;
  // A row's "Add a subscription account" when "Use my settings" routes elsewhere.
  onAddAccount?: () => void;
  // The id of the row's name, so each row's buttons say whose they are.
  describedBy?: string;
};

type End = "done" | "closed";
type Phase =
  | { at: "choices"; list: AccountChoice[] | null }
  | { at: "waiting"; url: string | null }
  | { at: "failed"; message: string };

const STATE: Record<AccountStatus["state"], string> = {
  signedIn: "Signed in",
  signedOut: "Not signed in",
  unknown: "Unknown",
  notChecked: "Not checked",
};
const KIND: Record<NonNullable<AccountStatus["kind"]>, string> = {
  subscription: "subscription",
  organization: "organization",
  console: "developer console",
  key: "key",
};

const UNKNOWN: AccountStatus = { state: "unknown", kind: null, routed: null };
const NO_LOGOUT = "This agent does not sign out through Peroun; use its own command.";

const text = (e: unknown) => (e instanceof Error ? e.message : String(e));
const quietly = (p: () => Promise<unknown>) =>
  void Promise.resolve()
    .then(p)
    .catch(() => {});

export const FALLBACK_NOTICE = "Peroun did not recognise this sign-in; finish it here";

// The tab takes the core's title and says why it opened.
function openFallback(opener: OpenTerminal, ptyId: string, title?: string) {
  const named = title
    ? Promise.resolve(title)
    : ptyList().then(
        (all) => all.find((p) => p.id === ptyId)?.title || "Sign in",
        () => "Sign in",
      );
  void named.then((t) => {
    opener.open(ptyId, t);
    raiseNotice({ sessionKey: "", title: FALLBACK_NOTICE, state: "needsYou", plain: true });
  });
}

const stateLine = (s: AccountStatus) =>
  s.state === "signedIn" && s.kind ? `${STATE.signedIn} (${KIND[s.kind]})` : STATE[s.state];

// One sign-in: the choices, then the wait for the browser. Its address lives only here.
function Flow({
  connection,
  inline = false,
  onEnd,
}: {
  connection: string;
  inline?: boolean;
  onEnd: (how: End, tab?: string) => void;
}) {
  const opener = useContext(TerminalOpener);
  const [phase, setPhase] = useState<Phase>({ at: "choices", list: null });
  const [openNote, setOpenNote] = useState<string | null>(null);
  const login = useRef<string | null>(null);
  // Events that arrive before the run's id are held until it comes.
  const early = useRef<AccountSignInEvent[] | null>(null);
  const alive = useRef(true);
  const end = useRef(onEnd);
  end.current = onEnd;

  const onEvent = useRef((_: AccountSignInEvent) => {});
  onEvent.current = (e) => {
    if (early.current) {
      early.current.push(e);
      return;
    }
    if (login.current === null || e.loginId !== login.current) return;
    if (e.phase === "url") {
      setPhase((p) => (p.at === "waiting" ? { at: "waiting", url: e.url ?? null } : p));
      return;
    }
    login.current = null;
    if (e.phase === "done") end.current("done");
    else if (e.phase === "failed")
      setPhase({ at: "failed", message: e.message ?? "The sign-in did not finish." });
    else {
      if (e.ptyId) openFallback(opener, e.ptyId);
      end.current("closed", e.ptyId);
    }
  };

  useEffect(() => {
    alive.current = true;
    const stop = onAccountSignIn((e) => onEvent.current(e));
    return () => {
      alive.current = false;
      stop();
      const running = login.current;
      if (running) quietly(() => accountSignInCancel(running));
    };
  }, []);

  const loading = phase.at === "choices" && phase.list === null;
  useEffect(() => {
    if (!loading) return;
    let live = true;
    const failed = (e: unknown) => live && setPhase({ at: "failed", message: text(e) });
    accountSignInChoices(connection).then((list) => {
      if (!live) return;
      if (list.length > 0) return setPhase({ at: "choices", list });
      accountSignInTerminal(connection, null).then((tab) => {
        if (!live) return;
        openFallback(opener, tab.ptyId, tab.title);
        end.current("closed", tab.ptyId);
      }, failed);
    }, failed);
    return () => {
      live = false;
    };
  }, [loading, connection, opener]);

  const choose = (choiceId: string) => {
    early.current = [];
    setPhase({ at: "waiting", url: null });
    accountSignIn(connection, choiceId).then(
      ({ loginId }) => {
        if (!alive.current) return quietly(() => accountSignInCancel(loginId));
        const held = early.current ?? [];
        early.current = null;
        login.current = loginId;
        for (const e of held) onEvent.current(e);
      },
      (e) => {
        early.current = null;
        if (alive.current) setPhase({ at: "failed", message: text(e) });
      },
    );
  };

  const openAgain = () => {
    const running = login.current;
    setOpenNote(null);
    if (!running) return;
    Promise.resolve()
      .then(() => accountSignInOpen(running))
      .catch((e) => alive.current && setOpenNote(text(e)));
  };

  const url = phase.at === "waiting" ? phase.url : null;
  return (
    <div className="account-flow">
      {phase.at === "choices" &&
        (phase.list ? (
          <ul className="account-choices">
            {phase.list.map((c) => (
              <li key={c.id}>
                <button type="button" className="dialog-button" onClick={() => choose(c.id)}>
                  {c.label}
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p role="status">Loading…</p>
        ))}
      {phase.at === "waiting" && <p role="status">Waiting for you to finish in the browser…</p>}
      {url && (
        <p className="account-address">
          <code>{url}</code>
          <button type="button" onClick={() => quietly(() => navigator.clipboard.writeText(url))}>
            Copy
          </button>
          <button type="button" onClick={openAgain}>
            Open again
          </button>
          {openNote && (
            <span role="status" className="account-note">
              {openNote}
            </span>
          )}
        </p>
      )}
      {phase.at === "failed" && (
        <>
          <p role="alert">{phase.message}</p>
          <button
            type="button"
            className="dialog-button"
            onClick={() => setPhase({ at: "choices", list: null })}
          >
            Try again
          </button>
        </>
      )}
      {(!inline || phase.at === "waiting") && (
        <button type="button" className="dialog-button" onClick={() => end.current("closed")}>
          Cancel
        </button>
      )}
    </div>
  );
}

function Panel({
  connection,
  onEnd,
}: {
  connection: string;
  onEnd: (how: End, tab?: string) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const id = useId();
  useModal(ref, () => onEnd("closed"));
  return createPortal(
    <div className="modal-backdrop">
      <div ref={ref} role="dialog" aria-modal="true" aria-labelledby={id} className="modal">
        <h2 id={id}>Sign in to the agent</h2>
        <Flow connection={connection} onEnd={onEnd} />
      </div>
    </div>,
    document.body,
  );
}

export function AccountSignIn({
  connection,
  place,
  onSignedIn,
  onAddAccount,
  describedBy,
}: AccountSignInProps) {
  const [status, setStatus] = useState<AccountStatus | null>(null);
  const [open, setOpen] = useState(false);
  const [out, setOut] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [noLogout, setNoLogout] = useState(false);
  // The card's inline sign-in, once it ended without signing in, gives way to "Sign in…".
  const [dismissed, setDismissed] = useState(false);
  const [round, setRound] = useState(0);
  const signedIn = useRef(onSignedIn);
  signedIn.current = onSignedIn;

  // Only the latest question's answer is shown.
  const asks = useRef(0);
  const ask = useCallback(() => {
    const n = ++asks.current;
    const shown = (s: AccountStatus) => {
      if (n !== asks.current) return s;
      setStatus(s);
      if (s.state !== "signedOut") setOut(false);
      return s;
    };
    return accountAuthStatus(connection).then(
      (answer) => shown(answer ?? UNKNOWN),
      () => shown(UNKNOWN),
    );
  }, [connection]);
  useEffect(() => void ask(), [ask]);

  // A sign-in finished in a fallback tab counts once the agent says so.
  const tab = useRef<string | null>(null);
  const exits = useRef<Promise<() => void> | null>(null);
  const exited = useRef<(p: PtyExit) => void>(() => {});
  useEffect(() => () => void exits.current?.then((u) => u()), []);
  exited.current = (p) => {
    if (p.id !== tab.current) return;
    tab.current = null;
    if (p.code !== 0) return;
    void ask().then((s) => s.state === "signedIn" && ended("done"));
  };

  const ended = (how: End, pty?: string) => {
    setOpen(false);
    setRound((n) => n + 1);
    void ask();
    if (pty) {
      tab.current = pty;
      exits.current ??= onPtyExit((p) => exited.current(p)).catch(() => () => {});
    }
    if (how !== "done") return setDismissed(true);
    setOut(false);
    signedIn.current?.();
  };

  const signOut = () => {
    setNote(null);
    accountSignOut(connection).then(
      (r) => {
        if (r.done) setOut(true);
        else if (!r.supported) {
          setNoLogout(true);
          setNote(NO_LOGOUT);
        }
        void ask();
      },
      (e) => setNote(text(e)),
    );
  };

  if (!status) return place === "card" ? <p role="status">Checking…</p> : null;
  if (
    place === "card" &&
    connection === "inherit" &&
    status.state === "signedOut" &&
    !status.routed &&
    !dismissed
  )
    return <Flow key={round} connection={connection} inline onEnd={ended} />;
  const showSignIn = !status.routed && (out || status.state !== "signedIn");
  return (
    <div className={`account-${place}`}>
      {status.routed ? (
        <p className="account-routed">
          Your agent settings send every run to {status.routed}; a sign-in here would not be used.
        </p>
      ) : (
        <span className="account-state">{out ? "Signed out" : stateLine(status)}</span>
      )}
      {status.routed && place === "row" && (
        <button type="button" aria-describedby={describedBy} onClick={() => onAddAccount?.()}>
          Add a subscription account
        </button>
      )}
      {showSignIn && (
        <button type="button" aria-describedby={describedBy} onClick={() => setOpen(true)}>
          Sign in…
        </button>
      )}
      {place === "row" && (
        <button
          type="button"
          aria-describedby={describedBy}
          onClick={noLogout ? () => setNote(NO_LOGOUT) : signOut}
        >
          {noLogout ? "How to sign out" : "Sign out"}
        </button>
      )}
      {note && (
        <span role="status" className="account-note">
          {note}
        </span>
      )}
      {open && <Panel connection={connection} onEnd={ended} />}
    </div>
  );
}

export default AccountSignIn;
