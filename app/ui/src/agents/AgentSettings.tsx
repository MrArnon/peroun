import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { AgentDescription } from "../agent-types";
import { type AgentInfo, agentsList, agentsRefreshHistory, type HistoryReport } from "../api";
import { useModal } from "../workspace/useModal";
import { AgentBadge, withMarks } from "./AgentBadge";
import * as api from "./agentsApi";
import "./agent-settings.css";

const MAX_NAME = 100;
const MAX_ARGS = 32;
const MAX_ARG = 1024;

const message = (e: unknown) => withMarks(e instanceof Error ? e.message : String(e));
const yes = (b: boolean) => (b ? "yes" : "no");
const chars = (s: string) => [...s].length;
const hidden = (s: string) => [...new Set([...s].filter((c) => withMarks(c) !== c))].map(withMarks);

const nameError = (name: string) => {
  const marks = hidden(name);
  if (marks.length > 0) return `The name holds hidden characters: ${marks.join(" ")}`;
  const n = chars(name);
  if (n === 0) return "Enter a name.";
  return n > MAX_NAME ? `A name has at most 100 characters; this one has ${n}.` : null;
};

const argLines = (text: string) =>
  text
    .split(/\r?\n/)
    .map((line, i) => ({ line, at: i + 1 }))
    .filter(({ line }) => line.trim() !== "");

const argsError = (lines: { line: string; at: number }[]) => {
  if (lines.length > MAX_ARGS) return `At most 32 arguments; this has ${lines.length}.`;
  for (const { line, at } of lines) {
    const marks = hidden(line);
    if (marks.length > 0) return `Line ${at} holds hidden characters: ${marks.join(" ")}`;
    const n = chars(line);
    if (n > MAX_ARG) return `Line ${at} has ${n} characters; an argument has at most 1,024.`;
  }
  return null;
};

// The command shows its words as they run, a word that is empty or holds a space in double quotes.
const argsOf = (command: string) =>
  (command.match(/"[^"]*"|[^ ]+/g) ?? [])
    .slice(1)
    .map((w) => (w.length > 1 && w.startsWith('"') && w.endsWith('"') ? w.slice(1, -1) : w))
    .join("\n");

type Results = { description?: AgentDescription; sessions?: HistoryReport; error?: string };

function CustomForm({
  agent,
  onClose,
  onSaved,
}: {
  agent: AgentInfo | null;
  onClose(): void;
  onSaved(info: AgentInfo): void;
}) {
  const ref = useRef<HTMLFormElement>(null);
  const uid = useId();
  const [name, setName] = useState(agent?.name ?? "");
  const [args, setArgs] = useState(agent ? argsOf(agent.command) : "");
  const [errors, setErrors] = useState<{ name?: string | null; args?: string | null }>({});
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useModal(ref, onClose);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const trimmed = name.trim();
    const lines = argLines(args);
    const found = { name: nameError(trimmed), args: argsError(lines) };
    setErrors(found);
    if (found.name || found.args) {
      document.getElementById(`${uid}${found.name ? "n" : "a"}`)?.focus();
      return;
    }
    if (busy) return;
    const sent = lines.map(({ line }) => line);
    setBusy(true);
    setFailure(null);
    (agent ? api.agentsUpdateCustom(agent.id, trimmed, sent) : api.agentsAddCustom(trimmed, sent))
      .then((info) => {
        onClose();
        if (info) onSaved(info);
      })
      .catch((err: unknown) => {
        setBusy(false);
        setFailure(message(err));
      });
  };
  const field = (id: string, error: string | null | undefined) => ({
    id: `${uid}${id}`,
    "aria-invalid": error ? true : undefined,
    "aria-describedby": `${uid}${id}h${error ? ` ${uid}${id}e` : ""}`,
  });

  return createPortal(
    <div className="modal-backdrop">
      <form
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${uid}t`}
        className="modal agent-form"
        onSubmit={submit}
      >
        <h2 id={`${uid}t`}>{agent ? "Edit agent" : "Add agent"}</h2>
        <div className="field">
          <label htmlFor={`${uid}n`}>Name</label>
          <input
            {...field("n", errors.name)}
            type="text"
            data-autofocus
            autoComplete="off"
            spellCheck={false}
            value={name}
            onChange={(e) => {
              setName(e.target.value);
              setErrors((v) => ({ ...v, name: null }));
            }}
          />
          <p id={`${uid}nh`} className="field-help">
            Up to 100 characters.
          </p>
          {errors.name && (
            <p id={`${uid}ne`} className="field-error">
              {errors.name}
            </p>
          )}
        </div>
        <div className="field">
          <label htmlFor={`${uid}a`}>Arguments</label>
          <textarea
            {...field("a", errors.args)}
            rows={4}
            autoComplete="off"
            spellCheck={false}
            value={args}
            onChange={(e) => {
              setArgs(e.target.value);
              setErrors((v) => ({ ...v, args: null }));
            }}
          />
          <p id={`${uid}ah`} className="field-help">
            One per line, up to 32 of 1,024 characters each. Empty lines are left out.
          </p>
          {errors.args && (
            <p id={`${uid}ae`} className="field-error">
              {errors.args}
            </p>
          )}
        </div>
        {failure && (
          <p role="alert" className="field-error">
            {failure}
          </p>
        )}
        <div className="modal-actions">
          <button type="button" className="dialog-button" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="dialog-button" data-variant="primary" disabled={busy}>
            {agent ? "Save" : "Choose program and add"}
          </button>
        </div>
      </form>
    </div>,
    document.body,
  );
}

function Description({ d }: { d: AgentDescription }) {
  const pairs: [string, string | number][] = [
    ["Program", withMarks([d.name ?? "Unnamed", d.version ?? ""].join(" ").trim())],
    ["Protocol version", d.protocolVersion],
    ["Loads sessions", yes(d.loadSession)],
    ["Lists sessions", yes(d.listSessions)],
    ["Resumes sessions", yes(d.resumeSession)],
    ["Closes sessions", yes(d.closeSession)],
    ["Takes images", yes(d.images)],
    ["Sign-in methods", d.authMethods.map((m) => withMarks(m.name)).join(", ") || "None"],
  ];
  return (
    <dl className="agent-description">
      {pairs.map(([k, v]) => (
        <div key={k}>
          <dt>{k}</dt> <dd>{v}</dd>{" "}
        </div>
      ))}
    </dl>
  );
}

const sessions = (h: HistoryReport) => {
  if (!h.supported) return "This agent does not list its sessions";
  const count = `${h.count} ${h.count === 1 ? "session" : "sessions"}`;
  return h.truncated || h.dropped > 0 ? `${count}; some were left out` : count;
};

function Confirm({
  name,
  busy,
  onYes,
  onNo,
}: {
  name: string;
  busy: boolean;
  onYes(): void;
  onNo(): void;
}) {
  const ref = useRef<HTMLButtonElement>(null);
  useEffect(() => ref.current?.focus(), []);
  return (
    <div className="agent-confirm">
      <p>{`Remove ${name}?`}</p>
      <button type="button" disabled={busy} onClick={onYes}>
        Remove
      </button>
      <button type="button" ref={ref} onClick={onNo}>
        Cancel
      </button>
    </div>
  );
}

export default function AgentSettings() {
  const uid = useId();
  const [agents, setAgents] = useState<AgentInfo[] | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  const [results, setResults] = useState<Record<string, Results>>({});
  const [editing, setEditing] = useState<{ agent: AgentInfo | null } | null>(null);
  const [asking, setAsking] = useState<string | null>(null);
  const [refocus, setRefocus] = useState<{ ids: string[] } | null>(null);

  // A reload can remove the focused button; focus then goes to the first of `ids` still shown.
  useEffect(() => {
    if (!refocus) return;
    const active = document.activeElement;
    if (active && active !== document.body) return;
    for (const id of refocus.ids) {
      const el = document.getElementById(id);
      if (el) return el.focus();
    }
  }, [refocus]);

  const loads = useRef(0);
  const load = () => {
    const n = ++loads.current;
    return Promise.resolve()
      .then(() => agentsList())
      .then(
        (l) => {
          if (n !== loads.current) return;
          setAgents(l?.agents ?? []);
          setNotice((n) => n ?? l?.notice ?? null);
          setFailure(null);
        },
        (e: unknown) => n === loads.current && setFailure(message(e)),
      );
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: loads once
  useEffect(() => void load(), []);

  const result = (id: string, r: Results) =>
    setResults((v) => ({ ...v, [id]: { ...v[id], ...r } }));
  const run = <T,>(
    id: string,
    label: string,
    work: () => Promise<T>,
    done: (v: T) => unknown,
    focusIds?: string[],
  ) => {
    const key = `${id}\n${label}`;
    setBusy((s) => new Set(s).add(key));
    result(id, { error: undefined });
    work()
      .then(done)
      .catch((e: unknown) => result(id, { error: message(e) }))
      .finally(() => {
        setBusy((s) => {
          const next = new Set(s);
          next.delete(key);
          return next;
        });
        if (focusIds) setRefocus({ ids: focusIds });
      });
  };
  const saved = (info: AgentInfo) => {
    setAgents((v) =>
      v?.some((a) => a.id === info.id)
        ? v.map((a) => (a.id === info.id ? info : a))
        : [...(v ?? []), info],
    );
    void load();
  };

  const row = (a: AgentInfo, i: number) => {
    const nameId = `${uid}r${i}`;
    const r = results[a.id] ?? {};
    const act = <T,>(label: string, work: () => Promise<T>, done: (v: T) => unknown = load) => (
      <button
        type="button"
        id={`${nameId}b${label}`}
        aria-describedby={nameId}
        disabled={busy.has(`${a.id}\n${label}`)}
        onClick={(e) => {
          const focused = document.activeElement === e.currentTarget;
          const ids = [`${nameId}b${label}`, `${nameId}bCheck`];
          run(a.id, label, work, done, focused ? ids : undefined);
        }}
      >
        {label}
      </button>
    );
    return (
      <li key={a.id} className="agent-row">
        <div className="agent-row-line">
          {a.custom ? (
            <>
              <strong id={nameId}>{withMarks(a.name)}</strong> <code>{withMarks(a.command)}</code>
            </>
          ) : (
            <>
              <span id={nameId}>
                <AgentBadge agentId={a.id} name={a.name} />
              </span>
              {a.licence && <span>Licence: {withMarks(a.licence)}</span>}
              {a.found ? (
                <span>Found at {withMarks(a.found)}</span>
              ) : (
                <span>
                  Not found{a.hint && "; install it with "}
                  {a.hint && <code>{withMarks(a.hint)}</code>}
                </span>
              )}
              {a.chosen && <span>Chosen program: {withMarks(a.chosen)}</span>}
            </>
          )}
        </div>
        <div className="agent-row-actions">
          {!a.custom &&
            act(
              "Choose program…",
              () => api.agentsPickProgram(a.id),
              (p) => p !== null && load(),
            )}
          {!a.custom && a.chosen && act("Use the default", () => api.agentsClearProgram(a.id))}
          {act(
            "Check",
            () => api.agentsDescribe(a.id),
            (d) => {
              result(a.id, { description: d });
              return load();
            },
          )}
          {a.consented && act("Forget", () => api.agentsForget(a.id))}
          {a.found &&
            act(
              "Read sessions",
              () => agentsRefreshHistory(a.id),
              (h) => {
                result(a.id, { sessions: h });
                return load();
              },
            )}
          {a.custom && (
            <>
              <button
                type="button"
                aria-describedby={nameId}
                onClick={() => setEditing({ agent: a })}
              >
                Edit
              </button>
              <button
                type="button"
                id={`${nameId}x`}
                aria-describedby={nameId}
                onClick={() => setAsking(a.id)}
              >
                Remove
              </button>
            </>
          )}
        </div>
        {asking === a.id && (
          <Confirm
            name={withMarks(a.name)}
            busy={busy.has(`${a.id}\nRemove`)}
            onYes={() =>
              run(
                a.id,
                "Remove",
                () => api.agentsRemoveCustom(a.id),
                () => {
                  setAsking(null);
                  document.getElementById(`${uid}add`)?.focus();
                  return load();
                },
              )
            }
            onNo={() => {
              setAsking(null);
              document.getElementById(`${nameId}x`)?.focus();
            }}
          />
        )}
        {r.description && <Description d={r.description} />}
        {r.sessions && <p role="status">{sessions(r.sessions)}</p>}
        {r.error && (
          <p role="alert" className="field-error">
            {r.error}
          </p>
        )}
      </li>
    );
  };

  const customs = agents?.filter((a) => a.custom) ?? [];
  return (
    <section className="settings-section agent-settings" aria-labelledby={`${uid}h`}>
      <h3 id={`${uid}h`}>Agents</h3>
      {notice && <p className="settings-hint">{withMarks(notice)}</p>}
      {failure && (
        <p role="alert" className="field-error">
          {failure}
        </p>
      )}
      <ul className="agent-list">
        <li className="agent-row">
          <strong>Default agent</strong>
          <span className="settings-hint">
            Runs through its own backend, with connection profiles.
          </span>
        </li>
        {agents?.map((a, i) => !a.custom && row(a, i))}
      </ul>
      {agents === null && !failure && <p className="settings-hint">Loading…</p>}
      <h4 className="settings-subhead">Custom agents</h4>
      {agents && customs.length === 0 && <p className="settings-hint">None yet</p>}
      {customs.length > 0 && (
        <ul className="agent-list">{agents?.map((a, i) => a.custom && row(a, i))}</ul>
      )}
      <button type="button" id={`${uid}add`} onClick={() => setEditing({ agent: null })}>
        Add agent…
      </button>
      {editing && (
        <CustomForm agent={editing.agent} onClose={() => setEditing(null)} onSaved={saved} />
      )}
    </section>
  );
}
