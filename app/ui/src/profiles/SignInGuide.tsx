// The guide beside a sign-in that waits: its steps, the code field and the terminal's state.
import { type FormEvent, type JSX, useContext, useEffect, useId, useRef, useState } from "react";
import type { PtyExit } from "../api";
import { ACCOUNT_CODE_MAX, ACCOUNT_CODE_MIN, ACCOUNT_STATUS_POLL_MS } from "../releaseLimits";
import { TerminalOpener } from "../workspace/terminalOpener";
import { onTabExit, REFUSED } from "./AccountSignIn";
import {
  accountAuthStatus,
  accountSignInCode,
  accountSignInTabCode,
  accountSignInTabState,
  onAccountSignIn,
} from "./accountApi";
import "./signInGuide.css";

export type GuideProps = {
  connection: string;
  target:
    | { loginId: string; printed: string | null }
    | { ptyId: string; title: string; login: boolean; choiceId: string | null };
  // "again": the parent starts the sign-in anew (a new run, or a new terminal sign-in).
  onEnd: (how: "done" | "closed" | "again") => void;
  // The panel's status line reads "Checking the code…" while this holds.
  onChecking?: (on: boolean) => void;
  // Another agent's connection: the command's name.
  agent?: string;
  // An own sign-in row: its step in the guide.
  own?: { step: string | null };
};
type Tab = Extract<GuideProps["target"], { ptyId: string }>;

const NOT_A_CODE = "This does not look like a sign-in code.";
const NO_CLIPBOARD = "Peroun could not read the clipboard; paste into the field and press Enter.";

const text = (e: unknown) => (e instanceof Error ? e.message : String(e));
const isCode = (s: string) =>
  s.length >= ACCOUNT_CODE_MIN && s.length <= ACCOUNT_CODE_MAX && /^[!"$-~]+#[!"$-~]+$/.test(s);

function Address({ url }: { url: string }) {
  const copy = () =>
    void Promise.resolve()
      .then(() => navigator.clipboard.writeText(url))
      .catch(() => {});
  return (
    <>
      {" "}
      <code>{url}</code>{" "}
      <button type="button" onClick={copy}>
        Copy address
      </button>{" "}
    </>
  );
}

// The code is held only while typed; it leaves in one call and the field is emptied.
function CodeField({ send, busy }: { send: (code: string) => Promise<void>; busy: boolean }) {
  const [value, setValue] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const [noClipboard, setNoClipboard] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const noteId = useId();
  // A refused send hands the focus back to the field once it enables again.
  const refocus = useRef(false);
  useEffect(() => {
    if (!refocus.current || busy) return;
    refocus.current = false;
    input.current?.focus();
  });

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const code = value.trim();
    if (!code) return;
    if (!isCode(code)) return setNote(NOT_A_CODE);
    setValue("");
    setNote(null);
    send(code).catch((err) => {
      refocus.current = true;
      setNote(text(err));
    });
  };
  const paste = () => {
    setNoClipboard(false);
    Promise.resolve()
      .then(() => navigator.clipboard.readText())
      .then(setValue, () => setNoClipboard(true))
      .then(() => input.current?.focus());
  };
  return (
    <>
      <form className="sign-in-code" onSubmit={submit}>
        <label>
          Paste the code
          <input
            ref={input}
            value={value}
            disabled={busy}
            aria-invalid={note ? true : undefined}
            aria-describedby={note ? noteId : undefined}
            onChange={(e) => setValue(e.target.value)}
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="off"
            spellCheck={false}
          />
        </label>
        <button type="button" disabled={busy} onClick={paste}>
          Paste
        </button>
      </form>
      {noClipboard && <p>{NO_CLIPBOARD}</p>}
      {note && (
        <p id={noteId} role="alert">
          {note}
        </p>
      )}
    </>
  );
}

// The waiting panel's code part: the field stays disabled from a send until the run answers.
function CodePart({
  loginId,
  printed,
  onChecking,
}: {
  loginId: string;
  printed: string | null;
  onChecking?: (on: boolean) => void;
}) {
  const [checking, setState] = useState(false);
  const report = useRef(onChecking);
  report.current = onChecking;
  // The panel hears it in the same update, so its focus never lags the field's.
  const setChecking = useRef((on: boolean) => {
    setState(on);
    report.current?.(on);
  }).current;
  useEffect(() => () => report.current?.(false), []);
  useEffect(
    () =>
      onAccountSignIn((e) => {
        if (e.loginId === loginId && e.phase !== "url") setChecking(false);
      }),
    [loginId, setChecking],
  );
  const send = (code: string) => {
    setChecking(true);
    return accountSignInCode(loginId, code).catch((e) => {
      setChecking(false);
      throw e;
    });
  };
  return (
    <div className="sign-in-part">
      <ol>
        <li>After you approve, the page shows a sign-in code with a Copy button. Press Copy.</li>
        <li>
          Press Paste, or paste the code into the field, then press Enter.
          <CodeField send={send} busy={checking} />
        </li>
        <li>
          Peroun types the code into the waiting sign-in and presses Enter. When the agent says you
          are signed in, this closes, the connection reads Signed in, and a session waiting for the
          sign-in starts.
        </li>
        {printed && (
          <li>
            No page opened? Open this address in your browser:
            <Address url={printed} />
            It shows the code to paste here.
          </li>
        )}
      </ol>
    </div>
  );
}

const STEP_1 =
  "Approve the sign-in in the browser page the agent opened. If none opened, open the address the terminal prints after “If the browser didn't open, visit:”, shown here too:";
const STEP_3_END =
  "Peroun types it at the terminal's “Paste code here if prompted >” line and presses Enter. You can also click the terminal, paste the code there and press Enter.";
const PREFIX = "Sign in: ";

type Seen = { address: string | null; refused: boolean; failed: boolean; signedIn?: boolean };

// The core's tab keep: a tab handed over is asked at most this long, one call a poll. Kept here,
// not in releaseLimits, so the first chunk does not carry it.
const ACCOUNT_TAB_KEEP_MS = 60_000;
const TAB_KEEP_CALLS = ACCOUNT_TAB_KEEP_MS / ACCOUNT_STATUS_POLL_MS;
const followed = new Set<string>();

// Asks a signed-in tab's state until it ends, so the core can end a prompt that shows late.
// It outlives the guide; a tab already followed is not taken twice. It starts once the guide's
// own `last` call has answered, so the two never ask at once.
function followUp(ptyId: string, last: Promise<{ ended: boolean } | null>) {
  if (followed.has(ptyId)) return;
  followed.add(ptyId);
  let left = TAB_KEEP_CALLS;
  const start = Date.now();
  const until = start + ACCOUNT_TAB_KEEP_MS;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let over = false;
  const stop = () => {
    over = true;
    clearTimeout(timer);
    followed.delete(ptyId);
  };
  const at = (when: number) => {
    if (over) return;
    if (left <= 0 || Math.max(when, Date.now()) > until) return stop();
    timer = setTimeout(ask, Math.max(0, when - Date.now()));
  };
  const next = (s: { ended: boolean } | null) =>
    s?.ended ? stop() : at(Date.now() + ACCOUNT_STATUS_POLL_MS);
  const ask = () => {
    left -= 1;
    accountSignInTabState(ptyId).then(next, stop);
  };
  void last.then((s) => (s?.ended ? stop() : at(start + ACCOUNT_STATUS_POLL_MS)), stop);
}

// Asks the status and the tab's state every poll, never two at once, and at the tab's end.
function useTabState(connection: string, ptyId: string, done: () => void): Seen {
  const [seen, setSeen] = useState<Seen>({ address: null, refused: false, failed: false });
  const finished = useRef(done);
  finished.current = done;
  useEffect(() => {
    let live = true;
    let gone = false;
    let asking = false;
    let again = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let exit: PtyExit | null = null;
    const ask = () => {
      if (!live) return;
      if (asking) {
        again = true;
        return;
      }
      asking = true;
      clearTimeout(timer);
      void Promise.all([
        accountAuthStatus(connection, true).catch(() => null),
        accountSignInTabState(ptyId).catch(() => null),
      ]).then(([status, state]) => {
        asking = false;
        if (!live) return;
        const ended = !!state?.ended || exit !== null;
        if (status?.state === "signedIn") {
          live = false;
          setSeen((s) => ({ ...s, signedIn: true }));
          // The core ends a tab's waiting login inside this call, by its own status.
          const last = ended ? null : accountSignInTabState(ptyId).catch(() => null);
          if (last) followUp(ptyId, last);
          return void Promise.resolve(last).then(() => !gone && finished.current());
        }
        const code = state?.ended ? state.code : (exit?.code ?? null);
        setSeen((s) => ({
          address: state?.address ?? s.address,
          refused: s.refused || !!state?.refused,
          failed: ended && code !== 0,
        }));
        if (again) {
          again = false;
          ask();
        } else if (!ended) timer = setTimeout(ask, ACCOUNT_STATUS_POLL_MS);
      });
    };
    const stop = onTabExit(ptyId, (p) => {
      exit = p;
      ask();
    });
    ask();
    return () => {
      live = false;
      gone = true;
      clearTimeout(timer);
      stop();
    };
  }, [connection, ptyId]);
  return seen;
}

function TabGuide({
  connection,
  tab,
  onEnd,
}: {
  connection: string;
  tab: Tab;
  onEnd: GuideProps["onEnd"];
}) {
  const opener = useContext(TerminalOpener);
  const end = useRef(onEnd);
  end.current = onEnd;
  const seen = useTabState(connection, tab.ptyId, () => end.current("done"));
  const command = tab.title.startsWith(PREFIX) ? tab.title.slice(PREFIX.length) : null;
  return (
    <section className="sign-in-guide" aria-label="Finish signing in">
      <h2>Finish signing in in the terminal</h2>
      {!tab.login && (
        <p>
          In the terminal, type <code>/login</code> and press Enter.
        </p>
      )}
      <p>
        {"Peroun opened the agent's own sign-in in the terminal tab "}
        {command === null ? (
          <code>{tab.title}</code>
        ) : (
          <>
            {PREFIX}
            <code>{command}</code>
          </>
        )}
        .
      </p>
      <ol>
        <li>
          {STEP_1}
          {seen.address && <Address url={seen.address} />} Use the newest page; an earlier one no
          longer works.
        </li>
        <li>If the page then shows a sign-in code, press its Copy button.</li>
        {tab.login ? (
          <li>
            Press Paste, or paste it here, then press Enter:
            <CodeField send={(code) => accountSignInTabCode(tab.ptyId, code)} busy={false} />
            {STEP_3_END}
          </li>
        ) : (
          <li>Paste the code in the terminal and press Enter.</li>
        )}
        <li>
          When the agent says you are signed in, this closes and the connection reads Signed in. If
          the terminal says the code was wrong or has expired, press Start again.
        </li>
      </ol>
      {seen.refused && <p role="alert">{REFUSED}</p>}
      <p role="status" className="sign-in-guide-ended">
        {seen.failed && !seen.refused
          ? "The sign-in in the terminal ended without signing in."
          : ""}
      </p>
      <div className="sign-in-guide-buttons">
        <button type="button" onClick={() => opener.focus(tab.ptyId)}>
          Show the terminal
        </button>
        <button type="button" disabled={seen.signedIn} onClick={() => end.current("again")}>
          Start again
        </button>
        <button type="button" onClick={() => end.current("closed")}>
          Close
        </button>
      </div>
    </section>
  );
}

export default function SignInGuide({
  connection,
  target,
  onEnd,
  onChecking,
}: GuideProps): JSX.Element {
  return "loginId" in target ? (
    <CodePart loginId={target.loginId} printed={target.printed} onChecking={onChecking} />
  ) : (
    <TabGuide connection={connection} tab={target} onEnd={onEnd} />
  );
}
