import {
  useCallback,
  useEffect,
  useId,
  useReducer,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import type { PlanLimit } from "../../agent-types";
import { boxes, subscribeDrafts } from "../drafts";
import {
  cancelToBox,
  continueAt,
  continueOf,
  moveContinue,
  scheduleContinue,
  subscribeContinue,
} from "../limitContinue";
import { onPlanSeen, planSeen } from "../planSeen";
import { readLastKnown, writeLastKnown } from "./lastKnown";
import type { PlanLimitsProps } from "./PlanLimitsSlot";
import "./planLimits.css";

export const PLAN_LIMIT_LOW = 10;

const USAGE_KINDS = ["anthropicApiKey", "gateway", "bedrock", "vertex"];
const ORDER: PlanLimit["window"][] = ["fiveHour", "sevenDay", "sevenDayModel", "overage", "other"];
const NONE = "Not reported yet";
const USAGE = "Usage-based: no plan limit";

/** The limit with the least left; a reached one first. */
export function tightest(limits: PlanLimit[]): PlanLimit | null {
  let best: PlanLimit | null = null;
  for (const l of limits) {
    if (l.status === "reached") return l;
    if (!best || (l.usedPercent ?? -1) > (best.usedPercent ?? -1)) best = l;
  }
  return best;
}

// The agent reports changes only, so a passed reset leaves no value to show.
const passed = (l: PlanLimit) => l.resetsAt !== null && l.resetsAt * 1000 <= Date.now();
const current = (l: PlanLimit): PlanLimit =>
  passed(l) ? { ...l, usedPercent: null, status: null, resetsAt: null } : l;

function name(l: PlanLimit): string {
  if (l.window === "fiveHour") return "5-hour";
  if (l.window === "sevenDay") return "Weekly";
  if (l.window === "sevenDayModel") return `Weekly, ${l.label ?? "per model"}`;
  if (l.window === "overage") return l.label ? "Extra usage, weekly" : "Extra usage";
  return l.label ?? "Other";
}

function when(ms: number): string {
  const d = new Date(ms);
  const time = d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  if (d.toDateString() === new Date().toDateString()) return time;
  return `${d.toLocaleDateString([], { month: "short", day: "numeric" })}, ${time}`;
}

const left = (l: PlanLimit) => (l.usedPercent === null ? null : Math.max(0, 100 - l.usedPercent));
const low = (l: PlanLimit) =>
  l.status === "warning" || l.status === "reached" || (left(l) ?? 100) < PLAN_LIMIT_LOW;
const share = (l: PlanLimit) => {
  const n = left(l);
  return n === null ? NONE : `${Math.floor(n)}% left`;
};
const resets = (l: PlanLimit) =>
  l.resetsAt === null ? "" : ` · resets ${when(l.resetsAt * 1000)}`;

function summary(l: PlanLimit): string {
  if (l.status === "reached") return `${name(l)} limit reached${resets(l)}`;
  if (l.usedPercent === null) return `${name(l)}: ${NONE}`;
  return `${name(l)}: ${share(l)}${resets(l)}${low(l) ? " · nearly used" : ""}`;
}

const ordered = (limits: PlanLimit[]) =>
  [...limits].sort((a, b) => ORDER.indexOf(a.window) - ORDER.indexOf(b.window));

const HANDOVER_MS = 5_000;

const shareOf = (l: PlanLimit) => (l.status === "reached" ? "limit reached" : share(l));

/** "Continue at" once a reached limit names its reset, then "Continues at" with "Cancel". */
function Continue({ sessionKey, top }: { sessionKey: string; top: PlanLimit }) {
  const sub = useCallback((cb: () => void) => subscribeContinue(cb), []);
  const pending = useSyncExternalStore(sub, () => continueOf(sessionKey));
  const open = useSyncExternalStore(subscribeDrafts, () => boxes.get(sessionKey)?.off === false);
  const reset = top.status === "reached" ? top.resetsAt : null;
  const id = `${top.window}:${top.label}`;
  const said = useId();
  // When the last press was; the store may answer it a render or more later.
  const pressed = useRef(0);
  // The pressed button gives way to the other one, which takes the focus.
  const button = useCallback((el: HTMLButtonElement | null) => {
    if (!el || !pressed.current) return;
    if (performance.now() - pressed.current < HANDOVER_MS) el.focus();
    pressed.current = 0;
  }, []);
  const shown = pending !== null || (reset !== null && open);
  // A press whose button does not come back hands the focus to nothing later.
  useEffect(() => {
    if (!shown) pressed.current = 0;
  });
  useEffect(() => {
    if (reset !== null) moveContinue(sessionKey, continueAt(reset), id);
  }, [sessionKey, reset, id]);
  if (pending !== null) {
    return (
      <p className="plan-limits-continue">
        <span id={said}>Continues at {when(pending)}</span> ·{" "}
        <button
          ref={button}
          type="button"
          aria-describedby={said}
          onClick={() => {
            pressed.current = performance.now();
            cancelToBox(sessionKey);
          }}
        >
          Cancel
        </button>
      </p>
    );
  }
  // Only a chat with its message box open can continue.
  if (reset === null || !open) return null;
  const at = continueAt(reset);
  return (
    <button
      ref={button}
      type="button"
      className="plan-limits-continue"
      onClick={() => {
        const box = boxes.get(sessionKey);
        pressed.current = performance.now();
        scheduleContinue(sessionKey, at, box?.get() ?? "", id);
        box?.set("");
      }}
    >
      Continue at {when(at)}
    </button>
  );
}

function Line({ sessionKey, connection }: { sessionKey: string; connection: string }) {
  const sub = useCallback((cb: () => void) => onPlanSeen(sessionKey, cb), [sessionKey]);
  const state = useSyncExternalStore(sub, () => planSeen(sessionKey));
  const [open, setOpen] = useState(false);
  const [, tick] = useReducer((n: number) => n + 1, 0);
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (state.limits.length) writeLastKnown(connection, state.limits);
  }, [connection, state.limits]);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);
  useEffect(() => {
    const next = Math.min(
      ...state.limits.filter((l) => l.resetsAt && !passed(l)).map((l) => (l.resetsAt ?? 0) * 1000),
    );
    if (!Number.isFinite(next)) return;
    const t = setTimeout(tick, Math.min(next - Date.now() + 1000, 2 ** 31 - 1));
    return () => clearTimeout(t);
  });
  if (!state.limits.length) {
    if (state.access === "usage") return <p className="plan-limits-line">{USAGE}</p>;
    if (state.access === "plan")
      return <p className="plan-limits-line">Plan limits: not reported yet</p>;
    return null;
  }
  const shown = ordered(state.limits.map(current));
  const top = tightest(shown) ?? shown[0];
  return (
    <div className="plan-limits" ref={box}>
      <button
        type="button"
        className={low(top) ? "plan-limits-line plan-limits-low" : "plan-limits-line"}
        aria-label={`${[top, ...shown.filter((l) => l !== top)].map(summary).join("; ")}; plan limits`}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? `${id}-d` : undefined}
        onClick={() => setOpen(!open)}
      >
        {summary(top)}
      </button>
      <Continue sessionKey={sessionKey} top={top} />
      {open && (
        <div className="plan-limits-popover" id={`${id}-d`} role="dialog" aria-labelledby={id}>
          <h3 id={id}>Plan limits</h3>
          <ul>
            {shown.map((l) => (
              <li key={`${l.window}:${l.label}`} className={low(l) ? "plan-limits-low" : undefined}>
                <span className="plan-limits-name">{name(l)}</span> {shareOf(l)}
                {resets(l)} · seen {when(l.seenAt)}
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

function Row({ connection, kind }: { connection: string; kind?: string }) {
  const [known] = useState(() => readLastKnown(connection));
  if (kind && USAGE_KINDS.includes(kind)) return <p className="plan-limits-row">{USAGE}</p>;
  const shown = known ? ordered(known.limits.map(current)) : [];
  const seen = shown.reduce((t, l) => Math.max(t, l.seenAt), 0) || (known?.seenAt ?? 0);
  const values = shown.map((l) => `${name(l)}: ${shareOf(l)}`).join(" · ");
  return (
    <p className="plan-limits-row">
      <span className="plan-limits-name">Plan limits:</span>{" "}
      {shown.length ? `${values} · seen ${when(seen)}` : NONE}
    </p>
  );
}

/** The session's plan-limits line and its popover, or a connection's last values. */
export default function PlanLimits({ sessionKey, connection, kind, place }: PlanLimitsProps) {
  if (place === "row") return <Row key={connection} connection={connection} kind={kind} />;
  return sessionKey ? <Line sessionKey={sessionKey} connection={connection} /> : null;
}
