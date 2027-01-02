import { useEffect, useId, useRef, useState } from "react";
import type { NodeStatus } from "../agent-types";
import { nodeStatus } from "../api";
import { osName } from "../ui/platform";
import "./node-panel.css";

export type NodePanelProps = { where: "start" | "settings"; status: NodeStatus };

const HIDDEN_KEY = "peroun.nodePanelHidden";
const ADDRESS = "https://nodejs.org/en/download";
const DAY_MS = 86_400_000;
const LINES = { mac: "brew install node", windows: "winget install OpenJS.NodeJS.LTS" };

const dateOf = (iso: string) =>
  new Date(`${iso}T00:00:00Z`).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  });

// "Not now" lasts for this start; an ending-soon hide lasts until 30 days before the date.
let hiddenNow = false;
const hiddenUntilNear = (s: NodeStatus) => {
  try {
    const kept = JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? "null") as { state?: string };
    return (
      kept?.state === "endingSoon" &&
      s.state === "endingSoon" &&
      !!s.endOfLife &&
      Date.now() < Date.parse(s.endOfLife) - 30 * DAY_MS
    );
  } catch {
    return false;
  }
};

const titleOf = (s: NodeStatus) =>
  s.state === "tooOld"
    ? "Node.js 22 or later is needed"
    : s.state === "pastEndOfLife"
      ? "This Node.js no longer gets security fixes"
      : s.state === "endingSoon"
        ? `This Node.js stops getting security fixes on ${dateOf(s.endOfLife ?? "")}`
        : "Node.js is needed";

const copy = (text: string) =>
  void Promise.resolve()
    .then(() => navigator.clipboard.writeText(text))
    .catch(() => {});

const shown = (b: Element) => !b.closest("[hidden],[aria-hidden='true']");

// The start area: the smallest ancestor holding a button outside the panel.
function startTarget(panel: HTMLElement): HTMLElement | null {
  for (let el = panel.parentElement; el; el = el.parentElement) {
    const buttons = [...el.querySelectorAll("button")].filter(shown);
    if (buttons.some((b) => !panel.contains(b))) return el;
  }
  return null;
}

export function NodePanel({ where, status }: NodePanelProps) {
  const [cur, setCur] = useState(status);
  const [given, setGiven] = useState(status);
  if (given !== status) {
    setGiven(status);
    setCur(status);
  }
  const [told, setTold] = useState<{ status: NodeStatus } | null>(null);
  const [checking, setChecking] = useState(false);
  const [line, setLine] = useState("");
  const [hidden, setHidden] = useState(() => hiddenNow || hiddenUntilNear(status));
  const root = useRef<HTMLElement>(null);
  const focusTo = useRef<HTMLElement | null>(null);
  const titleId = useId();
  const os = osName();
  const install = os === "linux" ? null : LINES[os];
  const closes = (s: NodeStatus) =>
    s.state === "ok" || (where === "start" && s.state === "endingSoon");
  const closed = closes(cur);
  const checkButton = useRef<HTMLButtonElement>(null);
  const refocus = useRef(false);

  useEffect(() => {
    if (checking || !refocus.current) return;
    refocus.current = false;
    checkButton.current?.focus();
  }, [checking]);

  useEffect(() => {
    if (!closed || !focusTo.current) return;
    const area = focusTo.current;
    focusTo.current = null;
    const target =
      where === "settings"
        ? area.querySelector<HTMLElement>("h3 button")
        : [...area.querySelectorAll("button")].find(shown);
    target?.focus();
  }, [closed, where]);

  // After the focus move above, so a start area that hides on this answer keeps focus.
  useEffect(() => {
    if (told) window.dispatchEvent(new CustomEvent("peroun-node-status", { detail: told.status }));
  }, [told]);

  if (closed || hidden) return null;

  const recheck = () => {
    refocus.current = document.activeElement === checkButton.current;
    setChecking(true);
    setLine("");
    new Promise<NodeStatus>((answer) => answer(nodeStatus(true)))
      .then(
        (next) => {
          if (closes(next) && root.current) {
            refocus.current = false;
            focusTo.current =
              where === "settings"
                ? (root.current.parentElement?.closest("section") ?? null)
                : startTarget(root.current);
          }
          setCur(next);
          setTold({ status: next });
          setLine(
            next.state === "missing" || next.state === "unreadable"
              ? "Still not found"
              : `Still Node.js ${next.version}`,
          );
        },
        () => {},
      )
      .finally(() => setChecking(false));
  };
  const notNow = () => {
    hiddenNow = true;
    try {
      localStorage.setItem(
        HIDDEN_KEY,
        JSON.stringify({ state: cur.state, at: new Date().toISOString().slice(0, 10) }),
      );
    } catch {}
    setHidden(true);
  };

  return (
    <section ref={root} className="node-panel" aria-labelledby={titleId}>
      <p id={titleId} className="node-panel-title">
        {titleOf(cur)}
      </p>
      {cur.path ? (
        <p>{`Found: ${cur.version ?? "an unreadable version"} at ${cur.path}`}</p>
      ) : (
        <details>
          <summary>{`Looked in ${cur.searched.length} folders`}</summary>
          <ul>
            {cur.searched.map((f) => (
              <li key={f}>
                <code>{f}</code>
              </li>
            ))}
          </ul>
        </details>
      )}
      <p>Install the current long-term support release:</p>
      {install ? (
        <p className="node-panel-copy">
          <code>{install}</code>
          <button type="button" onClick={() => copy(install)}>
            Copy the install command
          </button>
        </p>
      ) : (
        <p>Use your distribution's package if it is 22 or later, or the official one.</p>
      )}
      <p>Official downloads:</p>
      <p className="node-panel-copy">
        <code>{ADDRESS}</code>
        <button type="button" onClick={() => copy(ADDRESS)}>
          Copy the address
        </button>
      </p>
      <div className="node-panel-actions">
        <button ref={checkButton} type="button" disabled={checking} onClick={recheck}>
          {checking ? "Checking…" : "Check again"}
        </button>
        <button type="button" onClick={notNow}>
          Not now
        </button>
        <span role="status">{line}</span>
      </div>
    </section>
  );
}

export default NodePanel;
