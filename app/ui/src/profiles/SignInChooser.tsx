// Where to sign in: the default agent, its connections, the other agents' connections and rows.
import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import type { AgentAccountRow, ChooserFocus, TerminalOpened } from "../agent-types";
import { agentsAuthStatus } from "../agents/agentsApi";
import { type Profile, profilesList } from "../api";
import { ownLine, stateLine, text } from "./AccountSignIn";
import {
  accountAuthStatus,
  accountSignInTerminal,
  accountSignOut,
  agentsAccountRows,
  agentsOwnSignIn,
} from "./accountApi";
import "./signInChooser.css";

export type Picked =
  | { to: "panel"; connection: string }
  | { to: "tab"; connection: string; agent: string; tab: TerminalOpened }
  | { to: "own"; id: string; step: string | null; tab: TerminalOpened };

export type ChooserProps = {
  // None: the first entry.
  focus: ChooserFocus | null;
  onNewConnection?: (agent: string) => void;
  onPick: (picked: Picked) => void;
  onClose: () => void;
};

type Act =
  | { to: "panel"; c: string }
  | { to: "tab"; c: string; agent: string }
  | { to: "own"; id: string; step: string | null }
  | { to: "new"; agent: string };
type Entry = { key: string; label: ReactNode; kind: string; act: Act; agent?: string };
type Seen = { line: string; unchecked?: boolean; routed?: string | null };
type Built = { list: Entry[]; off: ReactNode[]; elsewhere: boolean };

const FOLDER = "A folder of its own";
const OWN = "Its own sign-in, one account, in your own setup";
const SIGNED_IN_ALREADY = "This connection is signed in already";
const NO_LOGOUT = "This agent does not sign out through Peroun; use its own command.";
// The owner said no to the tab's question: a cancel, not a failure.
const DECLINED = "The sign-in tab was not opened";

const code = (s: string) => <code>{s}</code>;
const lower = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);
const named = (name: string, command: string) => (
  <>
    {name} ({code(command)})
  </>
);

// The entries in the dialog's order; rows that are not ready are text under "Not offered here".
function build(profiles: Profile[], rows: AgentAccountRow[], add: boolean): Built {
  const list: Entry[] = [
    {
      key: "inherit",
      label: named("The default agent", "claude"),
      kind: OWN,
      act: { to: "panel", c: "inherit" },
    },
  ];
  for (const p of profiles)
    if (p.kind?.type === "account")
      list.push({
        key: p.id,
        label: named(p.name, "claude"),
        kind: FOLDER,
        act: { to: "panel", c: p.id },
      });
  for (const p of profiles) {
    const k = p.kind;
    const row = k?.type === "agentAccount" && rows.find((r) => r.id === k.agent);
    if (row && row.kind === "folder")
      list.push({
        key: p.id,
        label: named(p.name, row.command),
        kind: FOLDER,
        act: { to: "tab", c: p.id, agent: row.command },
        agent: row.id,
      });
  }
  const folders = rows.filter((r) => r.ready && r.kind === "folder");
  if (add)
    for (const r of folders)
      list.push({
        key: `new:${r.id}`,
        label: <>New connection for {code(r.command)}…</>,
        kind: FOLDER,
        act: { to: "new", agent: r.id },
        agent: r.id,
      });
  for (const r of rows)
    if (r.ready && r.kind === "own")
      list.push({
        key: `own:${r.id}`,
        label: code(r.command),
        kind: OWN,
        act: { to: "own", id: r.id, step: r.step },
        agent: r.id,
      });
  const off = rows
    .filter((r) => !r.ready && (r.missing || r.unavailable))
    .map((r) => (
      <li key={r.id}>
        {code(r.command)}: {r.missing ? <>needs {code(r.missing)}</> : lower(r.unavailable ?? "")}
      </li>
    ));
  return { list, off, elsewhere: !add && folders.length > 0 };
}

// An agent lands on its first connection, else its new connection, else its own entry.
function target(list: Entry[], f: ChooserFocus | null): Entry | undefined {
  if (f?.to === "connection") return list.find((e) => e.key === f.id) ?? list[0];
  if (f?.to !== "agent") return list[0];
  const of = (to: Act["to"]) => list.find((e) => e.agent === f.id && e.act.to === to);
  return of("tab") ?? of("new") ?? of("own") ?? list[0];
}

export default function SignInChooser({ focus, onNewConnection, onPick, onClose }: ChooserProps) {
  const [built, setBuilt] = useState<Built | null>(null);
  const [seen, setSeen] = useState<Record<string, Seen>>({});
  const [note, setNote] = useState("");
  const [working, setWorking] = useState<string | null>(null);
  const [out, setOut] = useState<string | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const alive = useRef(true);
  const focused = useRef(false);
  const id = useId();
  const add = !!onNewConnection;

  const put = useCallback(
    (key: string, s: Seen) => alive.current && setSeen((all) => ({ ...all, [key]: s })),
    [],
  );
  // Nothing unconsented runs on open: an agent connection and an own row answer without check.
  const askConn = useCallback(
    (c: string, check?: boolean) => {
      const asked = check ? accountAuthStatus(c, false, true) : accountAuthStatus(c);
      asked.then(
        (s) =>
          put(c, { line: stateLine(s), unchecked: s.state === "notChecked", routed: s.routed }),
        () => put(c, { line: "Unknown" }),
      );
    },
    [put],
  );
  const askOwn = useCallback(
    (row: string, check?: true) => {
      agentsAuthStatus(row, check).then(
        (s) => put(`own:${row}`, { line: ownLine(s), unchecked: s.state === "notChecked" }),
        () => put(`own:${row}`, { line: "Unknown" }),
      );
    },
    [put],
  );

  useEffect(() => {
    alive.current = true;
    root.current?.focus();
    Promise.resolve()
      .then(() => Promise.all([profilesList(), agentsAccountRows()]))
      .then(
        ([profiles, rows]) => {
          if (!alive.current) return;
          const b = build(profiles ?? [], rows ?? [], add);
          setBuilt(b);
          for (const e of b.list)
            if (e.act.to === "own") askOwn(e.act.id);
            else if (e.act.to !== "new") askConn(e.key);
        },
        (e) => alive.current && setNote(text(e)),
      );
    return () => {
      alive.current = false;
    };
  }, [add, askConn, askOwn]);

  useEffect(() => {
    if (!built || focused.current) return;
    focused.current = true;
    const e = target(built.list, focus);
    if (e) buttons.current.get(e.key)?.focus();
  }, [built, focus]);

  // A tab opens with the chooser still shown; a refusal stays here, the entry kept in focus.
  const choose = (e: Entry) => {
    const a = e.act;
    if (working) return;
    if (a.to === "panel") return !seen[e.key]?.routed && onPick({ to: "panel", connection: a.c });
    if (a.to === "new") {
      onNewConnection?.(a.agent);
      return onClose();
    }
    setWorking(e.key);
    setNote("");
    setOut(null);
    const opened = a.to === "tab" ? accountSignInTerminal(a.c, null) : agentsOwnSignIn(a.id);
    opened.then(
      (tab) => {
        if (!alive.current) return;
        if (a.to === "tab") onPick({ to: "tab", connection: a.c, agent: a.agent, tab });
        else onPick({ to: "own", id: a.id, step: a.step, tab });
      },
      (err) => {
        if (!alive.current) return;
        const line = text(err);
        setWorking(null);
        setNote(line === DECLINED ? "" : line);
        if (a.to === "tab" && line.startsWith(SIGNED_IN_ALREADY)) setOut(a.c);
        buttons.current.get(e.key)?.focus();
      },
    );
  };

  const signOut = (c: string) =>
    accountSignOut(c).then(
      (r) => {
        if (!alive.current) return;
        if (r?.done) {
          setOut(null);
          setNote("");
        } else setNote(r && !r.supported ? NO_LOGOUT : "Could not sign out; try again.");
        askConn(c);
      },
      (err) => alive.current && setNote(text(err)),
    );

  const onKey = (ev: KeyboardEvent<HTMLDivElement>) => {
    if (ev.key === "Escape") {
      ev.preventDefault();
      ev.stopPropagation();
      return onClose();
    }
    const box = root.current;
    if (!box) return;
    const at = document.activeElement as HTMLElement;
    if (ev.key === "Tab") {
      // An outer dialog's own trap would take the focus out of this one.
      ev.stopPropagation();
      const all = [...box.querySelectorAll<HTMLElement>("button")];
      const to = ev.shiftKey ? all.at(-1) : all[0];
      if (all.length && at === (ev.shiftKey ? all[0] : all.at(-1))) {
        ev.preventDefault();
        to?.focus();
      }
      return;
    }
    const all = [...box.querySelectorAll<HTMLElement>("[data-entry]")];
    const i = all.indexOf(at);
    const to = {
      ArrowDown: Math.min(i + 1, all.length - 1),
      ArrowUp: Math.max(i - 1, 0),
      Home: 0,
      End: all.length - 1,
    }[ev.key];
    if (to === undefined || !all[to]) return;
    ev.preventDefault();
    all[to].focus();
  };

  const entry = (e: Entry, i: number) => {
    const s = seen[e.key];
    const routed = e.act.to === "panel" && s?.routed;
    return (
      <li key={e.key}>
        <button
          ref={(el) => {
            if (el) buttons.current.set(e.key, el);
            else buttons.current.delete(e.key);
          }}
          id={`${id}e${i}`}
          type="button"
          data-entry=""
          className="chooser-entry"
          aria-describedby={`${id}k${i} ${id}s${i}`}
          aria-disabled={routed ? true : undefined}
          aria-busy={working === e.key || undefined}
          onClick={() => choose(e)}
        >
          {e.label}
        </button>
        <span id={`${id}k${i}`} className="chooser-line">
          {e.kind}
        </span>
        <span id={`${id}s${i}`} className="chooser-line">
          {routed
            ? `Sends every run to ${routed}; a sign-in here would not be used`
            : e.act.to === "new"
              ? ""
              : (s?.line ?? "Checking…")}
        </span>
        {s?.unchecked && (
          <button
            type="button"
            aria-describedby={`${id}e${i} ${id}k${i}`}
            onClick={() => (e.act.to === "own" ? askOwn(e.act.id, true) : askConn(e.key, true))}
          >
            Check
          </button>
        )}
      </li>
    );
  };

  return createPortal(
    <div className="modal-backdrop">
      <div
        ref={root}
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}t`}
        tabIndex={-1}
        className="modal sign-in-chooser"
        onKeyDown={onKey}
      >
        <h2 id={`${id}t`}>Where do you want to sign in?</h2>
        <p>
          Each agent signs in on its own. Sessions of different agents run side by side, each with
          its own sign-in.
        </p>
        {built && <ul className="chooser-entries">{built.list.map(entry)}</ul>}
        {built?.elsewhere && <p>Add a connection under Settings, Connections.</p>}
        {!!built?.off.length && (
          <>
            <h3>Not offered here</h3>
            <ul className="chooser-off">{built.off}</ul>
          </>
        )}
        <p role="status" className="chooser-status">
          {note}
        </p>
        <div className="modal-actions">
          {out && (
            <button type="button" onClick={() => signOut(out)}>
              Sign out
            </button>
          )}
          <button type="button" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
