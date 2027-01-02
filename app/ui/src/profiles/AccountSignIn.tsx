// The default agent's account: its state line and "Sign in…" in Settings, the panel in the card.
import { lazy, Suspense, useCallback, useContext, useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type {
  AccountChoice,
  AccountSignInEvent,
  AccountStatus,
  ChooserFocus,
} from "../agent-types";
import { accountSignInUrl, onPtyExit, type PtyExit, ptyClose, ptyList } from "../api";
import { TerminalOpener } from "../workspace/terminalOpener";
import { useModal } from "../workspace/useModal";
import {
  accountAuthStatus,
  accountSignIn,
  accountSignInCancel,
  accountSignInChoices,
  accountSignInTerminal,
  accountSignOut,
  onAccountSignIn,
} from "./accountApi";
import type { GuideProps } from "./SignInGuide";
import "./account.css";

const SignInGuide = lazy(() => import("./SignInGuide"));

export type AccountSignInProps = {
  // Neither `connection` nor `own` with `place="list"`: the chooser on its first entry.
  connection?: string;
  place: "row" | "card" | "form" | "list";
  // An own sign-in row's id.
  own?: string;
  focus?: ChooserFocus;
  onNewConnection?: (agent: string) => void;
  onSignedIn?: () => void;
  // A row's "Add a subscription account" when "Use my settings" routes elsewhere.
  onAddAccount?: () => void;
  // The id of the row's name, so each row's buttons say whose they are.
  describedBy?: string;
};

type End = "done" | "closed";
type Tab = Extract<GuideProps["target"], { ptyId: string }>;
type Opened = Omit<Tab, "title"> & { title?: string };
type Phase =
  | { at: "choices"; list: AccountChoice[] | null }
  | { at: "waiting"; id: string | null; url: string | null; again: boolean }
  | { at: "refused"; id: string }
  | { at: "failed"; message: string };

// This window's sign-ins in progress, per connection, and who shows a tab's guide.
type Busy = { run: { loginId: string } | Tab; owner: symbol; stop?: Promise<() => void> };
const busy = new Map<string, Busy>();
const guides = new Map<string, { tab: Tab; owner: symbol }>();
const watchers = new Set<(by: symbol | null) => void>();
const tabExits = new Map<string, Set<(p: PtyExit) => void>>();
const changed = (by: symbol | null) => {
  for (const w of [...watchers]) w(by);
};

export const REFUSED =
  "The agent did not accept the code. It may be mistyped, or older than the page allows. Start again for a new page.";

// The guide hears its tab's end through the record, which holds the one subscription.
export function onTabExit(ptyId: string, cb: (p: PtyExit) => void): () => void {
  const set = tabExits.get(ptyId) ?? new Set();
  tabExits.set(ptyId, set);
  set.add(cb);
  return () => {
    set.delete(cb);
    if (set.size === 0 && tabExits.get(ptyId) === set) tabExits.delete(ptyId);
  };
}

function clearBusy(connection: string, by: symbol | null, only?: Busy) {
  const b = busy.get(connection);
  if (!b || (only && b !== only)) return;
  busy.delete(connection);
  void b.stop?.then((u) => u());
  changed(by);
}

function setBusy(connection: string, run: Busy["run"], owner: symbol) {
  void busy.get(connection)?.stop?.then((u) => u());
  const b: Busy = { run, owner };
  if ("ptyId" in run)
    b.stop = onPtyExit((p) => {
      if (p.id !== run.ptyId) return;
      for (const cb of [...(tabExits.get(p.id) ?? [])]) cb(p);
      clearBusy(connection, null, b);
    }).catch(() => () => {});
  busy.set(connection, b);
  changed(owner);
}

const runOf = (connection: string, owner?: symbol) => {
  const b = busy.get(connection);
  return b && "loginId" in b.run && (!owner || b.owner === owner) ? b.run.loginId : null;
};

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

// The tab takes the core's title.
const titled = (t: Opened): Promise<Tab> =>
  (t.title
    ? Promise.resolve(t.title)
    : ptyList().then(
        (all) => all.find((p) => p.id === t.ptyId)?.title || "Sign in",
        () => "Sign in",
      )
  ).then((title) => ({ ...t, title }));

const stateLine = (s: AccountStatus) =>
  s.state === "signedIn" && s.kind ? `${STATE.signedIn} (${KIND[s.kind]})` : STATE[s.state];

// One sign-in: the choices, then the wait for the browser. Its address lives only here.
function Flow({
  connection,
  owner,
  inline = false,
  onEnd,
}: {
  connection: string;
  owner: symbol;
  inline?: boolean;
  onEnd: (how: End, tab?: Opened) => void;
}) {
  const [phase, setPhase] = useState<Phase>({ at: "choices", list: null });
  const [codeOpen, setCodeOpen] = useState(false);
  // Once opened the code part stays mounted, so folding it keeps a check in progress.
  const [codeKept, setCodeKept] = useState(false);
  const [checking, setChecking] = useState(false);
  const partId = useId();
  const statusLine = useRef<HTMLParagraphElement>(null);
  const startAgain = useRef<HTMLButtonElement>(null);
  const login = useRef<string | null>(null);
  const chosen = useRef("");
  // Events that arrive before the run's id are held until it comes.
  const early = useRef<AccountSignInEvent[] | null>(null);
  const alive = useRef(true);
  const end = useRef(onEnd);
  end.current = onEnd;
  const release = () => {
    const id = login.current;
    login.current = null;
    if (id && runOf(connection, owner) === id) clearBusy(connection, owner);
  };
  const leave = useRef(release);
  leave.current = release;

  const onEvent = useRef((_: AccountSignInEvent) => {});
  onEvent.current = (e) => {
    if (early.current) {
      early.current.push(e);
      return;
    }
    if (login.current === null || e.loginId !== login.current) return;
    if (e.phase === "url") {
      if (e.noBrowser) {
        setCodeOpen(true);
        setCodeKept(true);
      }
      setPhase((p) => (p.at === "waiting" ? { ...p, url: e.url ?? null } : p));
      return;
    }
    if (e.phase === "codeRefused") return setPhase({ at: "refused", id: e.loginId });
    release();
    if (e.phase === "done") end.current("done");
    else if (e.phase === "failed")
      // A refused code's run ends failed next; its "Start again" stays.
      setPhase((p) =>
        p.at === "refused" && p.id === e.loginId
          ? p
          : { at: "failed", message: e.message ?? "The sign-in did not finish." },
      );
    else
      end.current(
        "closed",
        e.ptyId ? { ptyId: e.ptyId, login: true, choiceId: chosen.current } : undefined,
      );
  };

  useEffect(() => {
    alive.current = true;
    const stop = onAccountSignIn((e) => onEvent.current(e));
    return () => {
      alive.current = false;
      stop();
      const running = login.current;
      leave.current();
      if (running) quietly(() => accountSignInCancel(running));
    };
  }, []);

  // The field disables while a code is checked, and a refusal unmounts it: the focus follows.
  useEffect(() => {
    if (checking) statusLine.current?.focus();
  }, [checking]);
  useEffect(() => {
    if (phase.at === "refused") startAgain.current?.focus();
  }, [phase.at]);

  // A run joined after its address went out asks the core for it once; a live event wins.
  const asked = useRef<string | null>(null);
  const lateId = phase.at === "waiting" && phase.url === null ? phase.id : null;
  useEffect(() => {
    if (lateId === null || asked.current === lateId) return;
    asked.current = lateId;
    accountSignInUrl(lateId).then(
      (url) => {
        if (!url || !alive.current) return;
        setPhase((p) =>
          p.at === "waiting" && p.id === lateId && p.url === null ? { ...p, url } : p,
        );
      },
      () => {},
    );
  }, [lateId]);

  const loading = phase.at === "choices" && phase.list === null;
  const pick = useRef((_: string) => {});
  useEffect(() => {
    if (!loading) return;
    let live = true;
    const failed = (e: unknown) => live && setPhase({ at: "failed", message: text(e) });
    accountSignInChoices(connection).then((list) => {
      if (!live) return;
      if (list.length === 1) return pick.current(list[0].id);
      if (list.length > 0) return setPhase({ at: "choices", list });
      accountSignInTerminal(connection, null).then((tab) => {
        if (live) end.current("closed", { ...tab, login: tab.login !== false, choiceId: null });
      }, failed);
    }, failed);
    return () => {
      live = false;
    };
  }, [loading, connection]);

  const choose = (choiceId: string, again = false) => {
    chosen.current = choiceId;
    early.current = [];
    setPhase({ at: "waiting", id: null, url: null, again });
    accountSignIn(connection, choiceId).then(
      ({ loginId }) => {
        if (!alive.current) return quietly(() => accountSignInCancel(loginId));
        const held = early.current ?? [];
        early.current = null;
        login.current = loginId;
        setBusy(connection, { loginId }, owner);
        setPhase((p) => (p.at === "waiting" ? { ...p, id: loginId } : p));
        for (const e of held) onEvent.current(e);
      },
      (e) => {
        early.current = null;
        if (alive.current) setPhase({ at: "failed", message: text(e) });
      },
    );
  };
  pick.current = choose;

  // A new run with the same choice; the old one's events are no longer followed.
  const openAgain = () => {
    const running = login.current;
    if (!running) return phase.at === "refused" && choose(chosen.current, true);
    release();
    void Promise.resolve()
      .then(() => accountSignInCancel(running))
      .catch(() => {})
      .then(() => alive.current && choose(chosen.current, true));
  };

  const cancel = (
    <button type="button" className="dialog-button" onClick={() => end.current("closed")}>
      Cancel
    </button>
  );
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
      {phase.at === "waiting" && (
        <>
          <p role="status" ref={statusLine} tabIndex={-1}>
            {checking ? "Checking the code…" : "Waiting for you to finish in the browser…"}
          </p>
          <p>
            A sign-in page opened in your browser. Approve the sign-in there; this closes on its
            own.
          </p>
          {phase.again && <p>A new sign-in page opened; use that one.</p>}
          <div className="account-buttons">
            <button type="button" className="dialog-button" onClick={openAgain}>
              Open the page again
            </button>
            {cancel}
          </div>
          <button
            type="button"
            className="account-disclosure"
            aria-expanded={codeOpen}
            aria-controls={partId}
            onClick={() => {
              setCodeOpen((o) => !o);
              setCodeKept(true);
            }}
          >
            The page shows a code instead?
          </button>
          <div id={partId} hidden={!codeOpen}>
            {codeKept && phase.id && (
              <Suspense fallback={null}>
                <SignInGuide
                  key={phase.id}
                  connection={connection}
                  target={{ loginId: phase.id, printed: phase.url }}
                  onEnd={() => {}}
                  onChecking={setChecking}
                />
              </Suspense>
            )}
          </div>
        </>
      )}
      {phase.at === "refused" && (
        <>
          <p role="alert">{REFUSED}</p>
          <div className="account-buttons">
            <button ref={startAgain} type="button" className="dialog-button" onClick={openAgain}>
              Start again
            </button>
            {cancel}
          </div>
        </>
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
      {!inline && (phase.at === "choices" || phase.at === "failed") && cancel}
    </div>
  );
}

function Panel({
  connection,
  owner,
  onEnd,
}: {
  connection: string;
  owner: symbol;
  onEnd: (how: End, tab?: Opened) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const id = useId();
  useModal(ref, () => onEnd("closed"));
  return createPortal(
    <div className="modal-backdrop">
      <div ref={ref} role="dialog" aria-modal="true" aria-labelledby={id} className="modal">
        <h2 id={id}>Sign in to the agent</h2>
        <Flow connection={connection} owner={owner} onEnd={onEnd} />
      </div>
    </div>,
    document.body,
  );
}

export function AccountSignIn({
  connection = "inherit",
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

  const alive = useRef(true);
  // Only the latest question's answer is shown, and none once unmounted.
  const asks = useRef(0);
  const ask = useCallback(() => {
    const n = ++asks.current;
    const shown = (s: AccountStatus) => {
      if (n !== asks.current || !alive.current) return s;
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

  const opener = useContext(TerminalOpener);
  const [mine] = useState(() => Symbol());
  const [, bump] = useState(0);
  // A sign-in another row or card of this connection ended: this one asks again.
  useEffect(() => {
    alive.current = true;
    let had = busy.has(connection);
    const heard = (by: symbol | null) => {
      const has = busy.has(connection);
      if (had && !has && by !== mine) void ask();
      had = has;
      bump((n) => n + 1);
    };
    watchers.add(heard);
    return () => {
      alive.current = false;
      watchers.delete(heard);
      if (guides.get(connection)?.owner === mine) {
        guides.delete(connection);
        changed(mine);
      }
    };
  }, [connection, ask, mine]);

  const showGuide = (tab: Tab) => {
    guides.set(connection, { tab, owner: mine });
    changed(mine);
  };
  // The tab opens focused; the guide shows beside it. A tab it replaces goes.
  const startTab = (t: Opened, old?: string) =>
    void titled(t).then((tab) => {
      opener.open(tab.ptyId, tab.title);
      if (old) opener.close?.(old);
      setBusy(connection, tab, mine);
      if (alive.current) showGuide(tab);
    });

  const ended = (how: End, tab?: Opened) => {
    setOpen(false);
    setRound((n) => n + 1);
    void ask();
    if (tab) startTab(tab);
    if (how !== "done") return setDismissed(true);
    setOut(false);
    signedIn.current?.();
  };

  const guideEnd = (how: "done" | "closed" | "again") => {
    const shown = guides.get(connection);
    guides.delete(connection);
    const b = busy.get(connection);
    const live = !!shown && !!b && "ptyId" in b.run && b.run.ptyId === shown.tab.ptyId;
    if (how !== "closed" && live) clearBusy(connection, mine);
    else changed(mine);
    if (how === "done") {
      setOut(false);
      void ask();
      signedIn.current?.();
    }
    if (how !== "again" || !shown) return;
    const { ptyId, choiceId } = shown.tab;
    void Promise.resolve()
      .then(() => (live ? ptyClose(ptyId) : undefined))
      .catch(() => {})
      .then(() => accountSignInTerminal(connection, choiceId))
      .then(
        (t) => startTab({ ...t, login: t.login !== false, choiceId }, ptyId),
        (e) => alive.current && setNote(text(e)),
      );
  };

  const signOut = () => {
    setNote(null);
    accountSignOut(connection).then(
      (r) => {
        if (!alive.current) return;
        if (r.done) setOut(true);
        else if (!r.supported) {
          setNoLogout(true);
          setNote(NO_LOGOUT);
        }
        void ask();
      },
      (e) => alive.current && setNote(text(e)),
    );
  };

  const b = busy.get(connection);
  const shown = guides.get(connection);
  const guide = shown?.owner === mine && (
    <Suspense fallback={null}>
      {createPortal(
        <SignInGuide
          key={shown.tab.ptyId}
          connection={connection}
          target={shown.tab}
          onEnd={guideEnd}
        />,
        document.body,
      )}
    </Suspense>
  );
  const cancelRun = () => {
    const id = runOf(connection);
    if (!id) return;
    quietly(() => accountSignInCancel(id));
    clearBusy(connection, mine);
  };

  if (!status) return place === "card" ? <p role="status">Checking…</p> : guide || null;
  if (
    place === "card" &&
    connection === "inherit" &&
    status.state === "signedOut" &&
    !status.routed &&
    !dismissed &&
    (!b || b.owner === mine)
  )
    return (
      <>
        <Flow key={round} connection={connection} owner={mine} inline onEnd={ended} />
        {guide}
      </>
    );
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
      {b && !status.routed ? (
        <>
          <span className="account-busy">Signing in…</span>
          {"loginId" in b.run ? (
            <button type="button" aria-describedby={describedBy} onClick={cancelRun}>
              Cancel
            </button>
          ) : (
            <button
              type="button"
              aria-describedby={describedBy}
              onClick={() => "ptyId" in b.run && showGuide(b.run)}
            >
              Show the guide
            </button>
          )}
        </>
      ) : (
        showSignIn && (
          <button type="button" aria-describedby={describedBy} onClick={() => setOpen(true)}>
            Sign in…
          </button>
        )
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
      {open && <Panel connection={connection} owner={mine} onEnd={ended} />}
      {guide}
    </div>
  );
}

export default AccountSignIn;
