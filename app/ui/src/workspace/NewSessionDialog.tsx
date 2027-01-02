import { useEffect, useId, useRef, useState } from "react";
import type { AgentAccountRow } from "../agent-types";
import {
  type AgentInfo,
  agentsList,
  chooseFolder,
  knownRepos,
  type Profile,
  type ProfileOption,
  profilesList,
  usableFolders,
  worktreeRule,
} from "../api";
import { ALL_MODES, startMode } from "../chat/modes";
import { useFieldText } from "../ui/field";
import { useModal } from "./useModal";

export type NewSessionValues = {
  repo: string;
  permissionMode: string;
  profileId: string;
  agentId: string | null;
  worktree: { description: string; ticket: string } | null;
};

export type Props = {
  onStart: (v: NewSessionValues) => void;
  onCancel: () => void;
  onError: (message: string) => void;
};

type Field = "folder" | "description" | "ticket";

const RECENT_KEY = "peroun.recentFolders";
const RECENT_MAX = 20;

const readRecent = (): string[] => {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
};

const writeRecent = (list: string[]) => {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(list));
  } catch {
    // storage unavailable: the choice still applies to this dialog
  }
};

const AGENT_KEY = "peroun.agent";

const readAgent = () => {
  try {
    return localStorage.getItem(AGENT_KEY) ?? "";
  } catch {
    return "";
  }
};

const CHOOSE = "\u0000choose";
const INHERIT: ProfileOption = { id: "inherit", name: "Use my settings" };

type Option = ProfileOption & { kind?: Profile["kind"] };
const agentOf = (p: Option) => (p.kind?.type === "agentAccount" ? p.kind.agent : null);

// The Profile choices and the line under them, for the chosen agent.
function profileChoice(
  agent: string,
  profiles: Option[],
  rows: AgentAccountRow[] | null,
): { options: Option[]; line: string } {
  if (!agent)
    return {
      options: profiles.filter((p) => !agentOf(p)),
      line: "The connection and models this session uses.",
    };
  if (!rows)
    return {
      options: [INHERIT],
      line: "Only the default agent uses connection profiles; this agent uses its own configuration",
    };
  if (rows.find((r) => r.id === agent)?.kind !== "folder")
    return { options: [INHERIT], line: "This agent uses its own sign-in and settings." };
  const own = profiles.filter((p) => agentOf(p) === agent);
  return own.length > 0
    ? { options: [INHERIT, ...own], line: "Use my settings, or a connection of this agent's own." }
    : { options: [INHERIT], line: "Add a connection for this agent under Settings, Connections." };
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function NewSessionDialog({ onStart, onCancel, onError }: Props) {
  const [known, setKnown] = useState<string[]>([]);
  const [recent, setRecent] = useState<string[]>(readRecent);
  const [profiles, setProfiles] = useState<Option[]>([INHERIT]);
  // Unknown until the rows load; without them another agent keeps today's line.
  const [rows, setRows] = useState<AgentAccountRow[] | null>(null);
  const [picked, setPicked] = useState<string | null>(null);
  const [folder, setFolder] = useState("");
  const [mode, setMode] = useState(() => startMode() ?? "");
  const [profileId, setProfileId] = useState(INHERIT.id);
  const profileTouched = useRef(false);
  const [agents, setAgents] = useState<AgentInfo[]>([]);
  const [agent, setAgent] = useState("");
  const agentTouched = useRef(false);
  const [useWorktree, setUseWorktree] = useState(false);
  const [description, setDescription] = useState("");
  const [ticket, setTicket] = useState("");
  const [needsTicket, setNeedsTicket] = useState(false);
  const [attempts, setAttempts] = useState(0);
  const [touched, setTouched] = useState<ReadonlySet<Field>>(new Set());
  const reasonId = useId();
  const form = useRef<HTMLFormElement>(null);
  useModal(form, onCancel);
  const report = useRef(onError);
  report.current = onError;

  const repos = [...new Set([...recent, ...known])];
  const selected = picked ?? repos[0] ?? CHOOSE;
  const repo = selected === CHOOSE ? folder.trim() : selected;

  const folderMissing = repos.length > 0 && repo === "";
  const descriptionMissing = useWorktree && description.trim() === "";
  const ticketMissing = useWorktree && needsTicket && ticket.trim() === "";
  const missing = folderMissing || descriptionMissing || ticketMissing;
  const show = (f: Field) => attempts > 0 || touched.has(f);
  const reason = folderMissing
    ? "Enter a folder path to start."
    : descriptionMissing
      ? "Enter a description to start."
      : ticketMissing
        ? "Enter a ticket to start."
        : null;
  const leave = (f: Field, isMissing: boolean) => {
    if (isMissing && !touched.has(f)) setTouched(new Set(touched).add(f));
  };

  const repoText = useFieldText("The folder the agent works in. Recent folders come first.", null);
  const folderText = useFieldText(
    repos.length > 0
      ? "Required. Full path to a folder on this computer."
      : "Full path to a folder on this computer.",
    show("folder") && folderMissing ? "Enter a folder path." : null,
  );
  const agentText = useFieldText(
    "The program this session runs. Settings → Agents lists them.",
    null,
  );
  const modeText = useFieldText(
    agent
      ? "This agent offers its own modes in the chat"
      : "What the agent may do without asking. Use my settings keeps the mode from your agent's own settings.",
    null,
  );
  const choice = profileChoice(agent, profiles, rows);
  const profileShown = choice.options.some((o) => o.id === profileId) ? profileId : INHERIT.id;
  const profileText = useFieldText(choice.line, null);
  const worktreeText = useFieldText(
    "Starts on a new branch in its own folder, so your checkout stays as it is.",
    null,
  );
  const descriptionText = useFieldText(
    "Required. A few words that name the new branch.",
    show("description") && descriptionMissing ? "Enter a description for the new branch." : null,
  );
  const ticketText = useFieldText(
    "Required by this repository's branch rule.",
    show("ticket") && ticketMissing ? "Enter the ticket this branch is for." : null,
  );

  useEffect(() => {
    if (attempts > 0) form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [attempts]);

  useEffect(() => {
    let alive = true;
    knownRepos().then(
      (r) => alive && setKnown(r),
      (e) => alive && report.current(message(e)),
    );
    const stored = readRecent();
    if (stored.length > 0) {
      (async () => usableFolders(stored))().then(
        (kept) => {
          if (!alive || !Array.isArray(kept)) return;
          if (kept.length !== stored.length) writeRecent(kept);
          setRecent((now) => now.filter((r) => kept.includes(r) || !stored.includes(r)));
        },
        () => {},
      );
    }
    // The Profile starts on the stored default; one that is gone reads as "Use my settings".
    const account = import("../profiles/accountApi");
    const storedDefault = account.then((a) => a.profilesDefaultGet()).catch(() => INHERIT.id);
    account
      .then((a) => a.agentsAccountRows())
      .then(
        (r) => alive && Array.isArray(r) && setRows(r),
        () => {},
      );
    Promise.all([profilesList(), storedDefault]).then(
      ([p, chosen]) => {
        if (!alive) return;
        setProfiles(p);
        if (!profileTouched.current && p.some((o) => o.id === chosen)) setProfileId(chosen);
      },
      (e) => alive && report.current(message(e)),
    );
    // Without the list the dialog still starts the default agent.
    Promise.resolve()
      .then(() => agentsList())
      .then(
        (l) => {
          if (!alive || !Array.isArray(l?.agents)) return;
          setAgents(l.agents);
          const last = readAgent();
          if (!agentTouched.current && l.agents.some((a) => a.id === last && a.found))
            setAgent(last);
        },
        () => {},
      );
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    setNeedsTicket(false);
    if (!useWorktree || !repo) return;
    let alive = true;
    worktreeRule(repo).then(
      (r) => alive && setNeedsTicket(r?.requiresTicket ?? false),
      (e) => alive && report.current(message(e)),
    );
    return () => {
      alive = false;
    };
  }, [useWorktree, repo]);

  const choose = () => {
    chooseFolder().then(
      (dir) => {
        if (!dir) return;
        const next = [dir, ...readRecent().filter((r) => r !== dir)].slice(0, RECENT_MAX);
        writeRecent(next);
        setRecent(next);
        setPicked(dir);
      },
      (e) => report.current(message(e)),
    );
  };

  const reveal = () => setAttempts((n) => n + 1);

  return (
    <div className="modal-backdrop">
      <form
        role="dialog"
        aria-modal="true"
        ref={form}
        aria-label="New session"
        className="modal"
        noValidate
        // Start stays disabled while a field is missing; trying it anyway shows which one.
        onClick={(e) => {
          if (missing && (e.target as Element).closest("[data-submit-slot]")) reveal();
        }}
        onKeyDown={(e) => {
          const t = e.target;
          const enter = e.key === "Enter" && !e.nativeEvent.isComposing;
          if (missing && enter && t instanceof HTMLInputElement && t.type === "text") {
            e.preventDefault();
            reveal();
          }
        }}
        onSubmit={(e) => {
          e.preventDefault();
          if (missing) {
            reveal();
            return;
          }
          try {
            localStorage.setItem(AGENT_KEY, agent);
          } catch {
            // storage unavailable: the choice still applies to this session
          }
          onStart({
            repo,
            permissionMode: agent ? "" : mode,
            profileId: profileShown,
            agentId: agent || null,
            worktree: useWorktree ? { description, ticket: needsTicket ? ticket : "" } : null,
          });
        }}
      >
        <h2>New session</h2>
        <fieldset className="field-group">
          <legend>Folder</legend>
          <div className="field">
            <label>
              Repository
              <select
                value={selected}
                aria-describedby={repoText.describedBy}
                onChange={(e) => setPicked(e.target.value)}
              >
                {repos.map((r) => (
                  <option key={r} value={r}>
                    {r}
                  </option>
                ))}
                <option value={CHOOSE}>Type a path…</option>
              </select>
            </label>
            {repoText.note}
            <button type="button" className="dialog-button" onClick={choose}>
              Choose folder…
            </button>
          </div>
          {selected === CHOOSE && (
            <div className="field">
              <label>
                Folder path
                <input
                  type="text"
                  value={folder}
                  aria-required={repos.length > 0 || undefined}
                  aria-invalid={folderText.invalid}
                  aria-describedby={folderText.describedBy}
                  onBlur={() => leave("folder", folderMissing)}
                  onChange={(e) => setFolder(e.target.value)}
                />
              </label>
              {folderText.note}
            </div>
          )}
        </fieldset>
        <fieldset className="field-group">
          <legend>Session</legend>
          <div className="field">
            <label>
              Agent
              <select
                value={agent}
                aria-describedby={agentText.describedBy}
                onChange={(e) => {
                  agentTouched.current = true;
                  profileTouched.current = true;
                  setProfileId(INHERIT.id);
                  setAgent(e.target.value);
                }}
              >
                <option value="">Default agent</option>
                {agents
                  .filter((a) => a.found || a.custom)
                  .map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name}
                    </option>
                  ))}
                {agents
                  .filter((a) => !a.found && !a.custom)
                  .map((a) => (
                    <option key={a.id} value={a.id} disabled>
                      {`${a.command} (not found)`}
                    </option>
                  ))}
              </select>
            </label>
            {agentText.note}
          </div>
          <div className="field">
            <label>
              Permission mode
              <select
                value={agent ? "" : mode}
                disabled={!!agent}
                aria-describedby={modeText.describedBy}
                onChange={(e) => setMode(e.target.value)}
              >
                <option value="">Use my settings</option>
                {ALL_MODES.map((m) => (
                  <option key={m.value} value={m.value}>
                    {m.label}
                  </option>
                ))}
              </select>
            </label>
            {modeText.note}
          </div>
          <div className="field">
            <label>
              Profile
              <select
                value={profileShown}
                disabled={!!agent && choice.options.length < 2}
                aria-describedby={profileText.describedBy}
                onChange={(e) => {
                  profileTouched.current = true;
                  setProfileId(e.target.value);
                }}
              >
                {choice.options.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
            </label>
            {profileText.note}
          </div>
        </fieldset>
        <fieldset className="field-group">
          <legend>Worktree</legend>
          <div className="field">
            <label className="inline">
              <input
                type="checkbox"
                checked={useWorktree}
                aria-describedby={worktreeText.describedBy}
                onChange={(e) => setUseWorktree(e.target.checked)}
              />
              Use a worktree
            </label>
            {worktreeText.note}
          </div>
          {useWorktree && (
            <div className="field">
              <label>
                Description
                <input
                  type="text"
                  value={description}
                  aria-required="true"
                  aria-invalid={descriptionText.invalid}
                  aria-describedby={descriptionText.describedBy}
                  onBlur={() => leave("description", descriptionMissing)}
                  onChange={(e) => setDescription(e.target.value)}
                />
              </label>
              {descriptionText.note}
            </div>
          )}
          {useWorktree && needsTicket && (
            <div className="field">
              <label>
                Ticket
                <input
                  type="text"
                  value={ticket}
                  aria-required="true"
                  aria-invalid={ticketText.invalid}
                  aria-describedby={ticketText.describedBy}
                  onBlur={() => leave("ticket", ticketMissing)}
                  onChange={(e) => setTicket(e.target.value)}
                />
              </label>
              {ticketText.note}
            </div>
          )}
        </fieldset>
        <div className="modal-actions">
          {reason && (
            <span id={reasonId} className="field-help start-reason">
              {reason}
            </span>
          )}
          <button type="button" className="dialog-button" onClick={onCancel}>
            Cancel
          </button>
          <span className="submit-slot" data-submit-slot>
            <button
              type="submit"
              className="dialog-button"
              data-variant="primary"
              disabled={missing}
              aria-describedby={reason ? reasonId : undefined}
            >
              Start
            </button>
          </span>
        </div>
      </form>
    </div>
  );
}
