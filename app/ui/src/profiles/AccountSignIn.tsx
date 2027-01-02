// A connection's state line and "Sign in…", an own row, and what the sign-in chooser opens.
import {
  type ComponentType,
  lazy,
  type ReactNode,
  Suspense,
  useCallback,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import type {
  AccountChoice,
  AccountSignInEvent,
  AccountStatus,
  AuthStatus,
  ChooserFocus,
} from "../agent-types";
import { agentsAuthStatus } from "../agents/agentsApi";
import { accountSignInUrl, onPtyExit, type PtyExit, profilesList, ptyClose, ptyList } from "../api";
import { TerminalOpener } from "../workspace/terminalOpener";
import { useModal } from "../workspace/useModal";
import {
  accountAuthStatus,
  accountSignIn,
  accountSignInCancel,
  accountSignInChoices,
  accountSignInTerminal,
  accountSignOut,
  agentsAccountRows,
  onAccountSignIn,
} from "./accountApi";
import type { ChooserProps, Picked } from "./SignInChooser";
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

// This window's sign-ins in progress, per connection, and who shows a tab's guide. An own
// row's guide is keyed "own:<id>" and has no run.
type Extra = { agent?: string; own?: { step: string | null } };
type Busy = { run: { loginId: string } | Tab; owner: symbol; stop?: Promise<() => void> };
const busy = new Map<string, Busy>();
const guides = new Map<string, Extra & { tab: Tab; owner: symbol }>();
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
const NO_OWN_SIGN_OUT = "This agent signs out in its own way; see its help.";
export const OWN_UNKNOWN = "The agent shows its sign-in in its own screen.";

export const text = (e: unknown) => (e instanceof Error ? e.message : String(e));

// An own row's answer, as the agent's protocol gives it.
export const ownLine = (s: AuthStatus) =>
  s.state === "authenticated"
    ? s.account
      ? `Signed in as ${s.account}`
      : "Signed in"
    : ({
        unauthenticated: "Not signed in",
        notRequired: "No sign-in needed",
        notChecked: "Not checked",
      }[s.state as string] ?? "Unknown");

// Backticked words show as code.
const coded = (s: string): ReactNode =>
  // biome-ignore lint/suspicious/noArrayIndexKey: the parts never move, and a text may repeat one.
  s.split("`").map((part, i) => (i % 2 ? <code key={i}>{part}</code> : part));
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

export const stateLine = (s: AccountStatus) =>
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

const nameOf = (id: string | undefined) => (id ? document.getElementById(id) : null);

type HubEnd = (connection: string, how: End, panel: boolean) => void;
type Chosen = { C: ComponentType<ChooserProps>; focus: ChooserFocus | null };

// What every "Sign in…" opens: the chooser, then one panel or the tabs' guides, one at a time.
function useHub(
  mine: symbol,
  describedBy: string | undefined,
  onNewConnection: ((agent: string) => void) | undefined,
  onEnd: HubEnd,
  onNote: (note: string) => void,
) {
  const opener = useContext(TerminalOpener);
  const [chosen, setChosen] = useState<Chosen | null>(null);
  const [failed, setFailed] = useState(false);
  const [panel, setPanel] = useState<string | null>(null);
  const [, bump] = useState(0);
  const pressed = useRef<HTMLElement | null>(null);
  const alive = useRef(true);
  const cb = useRef({ onEnd, onNote });
  cb.current = { onEnd, onNote };
  useEffect(() => {
    alive.current = true;
    const heard = () => bump((n) => n + 1);
    watchers.add(heard);
    return () => {
      alive.current = false;
      watchers.delete(heard);
      const left = [...guides].filter(([, g]) => g.owner === mine);
      for (const [key] of left) guides.delete(key);
      if (left.length) changed(mine);
    };
  }, [mine]);

  const back = () => {
    const el = pressed.current;
    (el?.isConnected ? el : nameOf(describedBy))?.focus();
  };
  // A pressed button that goes away while focused hands the focus to the row's name.
  const keep = useCallback(
    (el: HTMLButtonElement | null) => {
      if (!el) return;
      return () => {
        if (document.activeElement !== el) return;
        queueMicrotask(() => {
          if (!el.isConnected) nameOf(describedBy)?.focus();
        });
      };
    },
    [describedBy],
  );

  // A panel whose opener went in the same update hands the focus to the row's name.
  const hadPanel = useRef(false);
  useEffect(() => {
    if (panel) hadPanel.current = true;
    else if (hadPanel.current) {
      hadPanel.current = false;
      if (!pressed.current?.isConnected && document.activeElement === document.body)
        nameOf(describedBy)?.focus();
    }
  }, [panel, describedBy]);

  const show = (key: string, tab: Tab, extra: Extra = {}) => {
    guides.set(key, { ...extra, tab, owner: mine });
    changed(mine);
  };
  // The tab opens focused; the guide shows beside it. A tab it replaces goes.
  const startTab = (key: string, t: Opened, extra: Extra = {}, old?: string) =>
    void titled(t).then((tab) => {
      opener.open(tab.ptyId, tab.title);
      if (old && old !== tab.ptyId) opener.close?.(old);
      // Only the default agent's tabs are runs a row follows; an agent's tab ends by its guide.
      if (!extra.own && !extra.agent) setBusy(key, tab, mine);
      if (alive.current) show(key, tab, extra);
    });

  const open = (focus: ChooserFocus | null, el: HTMLElement) => {
    pressed.current = el;
    setFailed(false);
    el.setAttribute("aria-busy", "true");
    const done = () => el.removeAttribute("aria-busy");
    import("./SignInChooser").then(
      (m) => {
        done();
        if (alive.current) setChosen({ C: m.default, focus });
      },
      () => {
        done();
        if (alive.current) setFailed(true);
      },
    );
  };

  // A panel opens once the chooser is gone, the pressed button its opener; a tab keeps focus.
  const pick = (p: Picked) => {
    setChosen(null);
    if (p.to === "panel") {
      back();
      return setPanel(p.connection);
    }
    const t = { ...p.tab, login: false, choiceId: null };
    if (p.to === "own") startTab(`own:${p.id}`, t, { own: { step: p.step } });
    else startTab(p.connection, t, { agent: p.agent });
  };

  const ended = (connection: string) => (how: End, tab?: Opened) => {
    setPanel(null);
    if (tab) startTab(connection, tab);
    cb.current.onEnd(connection, how, true);
  };

  const guideEnd = (key: string) => (how: "done" | "closed" | "again") => {
    const shown = guides.get(key);
    guides.delete(key);
    if (shown?.own) {
      changed(mine);
      return cb.current.onEnd(key, "closed", false);
    }
    const b = busy.get(key);
    const live = !!shown && !!b && "ptyId" in b.run && b.run.ptyId === shown.tab.ptyId;
    if (how !== "closed" && live) clearBusy(key, mine);
    else changed(mine);
    if (how === "done") cb.current.onEnd(key, "done", false);
    if (how !== "again" || !shown) return;
    const { ptyId, choiceId } = shown.tab;
    void Promise.resolve()
      .then(() => (live || shown.agent ? ptyClose(ptyId) : undefined))
      .catch(() => {})
      .then(() => accountSignInTerminal(key, choiceId))
      .then(
        (t) =>
          startTab(
            key,
            { ...t, login: t.login !== false, choiceId },
            { agent: shown.agent },
            ptyId,
          ),
        (e) => alive.current && cb.current.onNote(text(e)),
      );
  };

  const C = chosen?.C;
  const view = (
    <>
      {failed && (
        <p role="alert" className="account-note">
          The sign-in choices could not load.
        </p>
      )}
      {C && (
        <C
          focus={chosen.focus}
          onNewConnection={onNewConnection}
          onPick={pick}
          onClose={() => {
            back();
            setChosen(null);
          }}
        />
      )}
      {panel && <Panel connection={panel} owner={mine} onEnd={ended(panel)} />}
      {[...guides]
        .filter(([, g]) => g.owner === mine)
        .map(([key, g]) => (
          <Suspense key={g.tab.ptyId} fallback={null}>
            {createPortal(
              <SignInGuide
                connection={g.own ? key.slice(4) : key}
                target={g.tab}
                agent={g.agent}
                own={g.own}
                onEnd={guideEnd(key)}
              />,
              document.body,
            )}
          </Suspense>
        ))}
    </>
  );
  return { open, keep, view, show, startTab };
}

function ConnectionSignIn({
  connection = "inherit",
  place,
  focus,
  onNewConnection,
  onSignedIn,
  onAddAccount,
  describedBy,
}: AccountSignInProps) {
  const [status, setStatus] = useState<AccountStatus | null>(null);
  const [out, setOut] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [noLogout, setNoLogout] = useState(false);
  // An agent connection offers "Sign in…" signed in too: the chooser says what it takes.
  const [agentOwn, setAgentOwn] = useState(false);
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

  const signedInNow = status?.state === "signedIn";
  useEffect(() => {
    if (!signedInNow || connection === "inherit") return;
    let live = true;
    Promise.resolve()
      .then(profilesList)
      .then(
        (all) =>
          live &&
          setAgentOwn(!!all?.some?.((p) => p.id === connection && p.kind.type === "agentAccount")),
        () => {},
      );
    return () => {
      live = false;
    };
  }, [signedInNow, connection]);

  const [mine] = useState(() => Symbol());
  const onEnd: HubEnd = (c, how, panel) => {
    if (c !== connection) return;
    if (panel) setRound((n) => n + 1);
    void ask();
    if (how !== "done") return panel && setDismissed(true);
    setOut(false);
    signedIn.current?.();
  };
  const hub = useHub(mine, describedBy, onNewConnection, onEnd, setNote);
  // A sign-in another row or card of this connection ended: this one asks again.
  useEffect(() => {
    alive.current = true;
    let had = busy.has(connection);
    const heard = (by: symbol | null) => {
      const has = busy.has(connection);
      if (had && !has && by !== mine) void ask();
      had = has;
    };
    watchers.add(heard);
    return () => {
      alive.current = false;
      watchers.delete(heard);
    };
  }, [connection, ask, mine]);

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
  const cancelRun = () => {
    const id = runOf(connection);
    if (!id) return;
    quietly(() => accountSignInCancel(id));
    clearBusy(connection, mine);
  };
  const here: ChooserFocus = focus ?? { to: "connection", id: connection };
  const choose = (name: string) => (
    <button
      ref={hub.keep}
      type="button"
      aria-describedby={describedBy}
      onClick={(e) => hub.open(here, e.currentTarget)}
    >
      {name}
    </button>
  );

  if (!status) return place === "card" ? <p role="status">Checking…</p> : hub.view;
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
        <Flow
          key={round}
          connection={connection}
          owner={mine}
          inline
          onEnd={(how, tab) => {
            if (tab) hub.startTab(connection, tab);
            onEnd(connection, how, true);
          }}
        />
        {choose("Sign in somewhere else…")}
        {hub.view}
      </>
    );
  const showSignIn = !status.routed && (out || status.state !== "signedIn" || agentOwn);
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
              onClick={() => "ptyId" in b.run && hub.show(connection, b.run)}
            >
              Show the guide
            </button>
          )}
        </>
      ) : (
        showSignIn && choose("Sign in…")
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
      {hub.view}
    </div>
  );
}

const none = () => {};

// An agent's own sign-in: its answer, the chooser on it, and how it signs out. Peroun never
// signs it out.
function OwnSignIn({
  own,
  place,
  focus,
  onNewConnection,
  describedBy,
}: AccountSignInProps & { own: string }) {
  const [status, setStatus] = useState<AuthStatus | null>(null);
  const [note, setNote] = useState<ReactNode>(null);
  const [mine] = useState(() => Symbol());
  const asks = useRef(0);
  const ask = useCallback(
    (check?: true) => {
      const n = ++asks.current;
      const shown = (s: AuthStatus) => n === asks.current && setStatus(s);
      agentsAuthStatus(own, check).then(shown, () => shown({ state: "unknown", account: null }));
    },
    [own],
  );
  // Its guide's end asks again, without check: the program was consented to by then.
  const hub = useHub(mine, describedBy, onNewConnection, () => ask(), setNote);
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    ask();
    return () => {
      alive.current = false;
      asks.current += 1;
    };
  }, [ask]);
  const howOut = () =>
    void agentsAccountRows()
      .then((rows) => rows.find((r) => r.id === own)?.signOut ?? null)
      .catch(() => null)
      .then((t) => alive.current && setNote(coded(t ?? NO_OWN_SIGN_OUT)));
  const line = status ? ownLine(status) : "Checking…";
  return (
    <div className={`account-${place}`}>
      <span className="account-state">{line}</span>
      {line === "Unknown" && <span className="account-note">{OWN_UNKNOWN}</span>}
      {status?.state === "notChecked" && (
        <button type="button" aria-describedby={describedBy} onClick={() => ask(true)}>
          Check
        </button>
      )}
      <button
        ref={hub.keep}
        type="button"
        aria-describedby={describedBy}
        onClick={(e) => hub.open(focus ?? { to: "agent", id: own }, e.currentTarget)}
      >
        Sign in…
      </button>
      <button type="button" aria-describedby={describedBy} onClick={howOut}>
        How to sign out
      </button>
      {note && (
        <span role="status" className="account-note">
          {note}
        </span>
      )}
      {hub.view}
    </div>
  );
}

// Connections' constant way in: the chooser on its first entry.
function ListSignIn({ focus, onNewConnection, describedBy }: AccountSignInProps) {
  const [mine] = useState(() => Symbol());
  const [note, setNote] = useState<string | null>(null);
  const hub = useHub(mine, describedBy, onNewConnection, none, setNote);
  return (
    <div className="account-list">
      <button
        ref={hub.keep}
        type="button"
        onClick={(e) => hub.open(focus ?? null, e.currentTarget)}
      >
        Sign in somewhere else…
      </button>
      {note && <span role="status">{note}</span>}
      {hub.view}
    </div>
  );
}

export function AccountSignIn(props: AccountSignInProps) {
  if (props.own) return <OwnSignIn {...props} own={props.own} />;
  if (props.place === "list" && !props.connection) return <ListSignIn {...props} />;
  return <ConnectionSignIn {...props} />;
}

export default AccountSignIn;
