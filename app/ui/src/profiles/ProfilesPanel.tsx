import { lazy, Suspense, useCallback, useEffect, useId, useRef, useState } from "react";
import type { AgentAccountRow } from "../agent-types";
import { type Profile, profileDelete, profileSave, profilesList } from "../api";
import { PlanLimitsSlot } from "../chat/planLimits/PlanLimitsSlot";
import { lazyPart, whenIdle } from "../ui/lazyPart";

const ProfileForm = lazyPart(
  () => import("./ProfileForm").then((m) => m.ProfileForm),
  () => <p role="alert">The profile form could not load.</p>,
);
whenIdle(() => void ProfileForm.preload());

const AccountSignIn = lazy(() => import("./AccountSignIn"));

// Loaded on use, so the account calls stay out of the chunks that load this panel.
const accountApi = () => import("./accountApi");

const INHERIT = "inherit";
const NEW = "\u0000new";
const NOT_HERE = "Connections for this agent are not available on this system";

const agentOf = (p: Profile) => (p.kind?.type === "agentAccount" ? p.kind.agent : null);

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

type Props = { onChanged?: () => void };

export function ProfilesPanel({ onChanged }: Props) {
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [selected, setSelected] = useState<string>(NEW);
  const [fresh, setFresh] = useState(0);
  const [account, setAccount] = useState(false);
  const [defaultId, setDefaultId] = useState(INHERIT);
  const [error, setError] = useState<string | null>(null);
  // Unknown until the rows load; a failed load keeps today's list.
  const [rows, setRows] = useState<AgentAccountRow[] | null>(null);
  const [newAgent, setNewAgent] = useState<string | undefined>(undefined);
  const rowId = useId();
  const groupId = useId();

  useEffect(() => {
    let alive = true;
    void accountApi()
      .then((a) => a.agentsAccountRows())
      .then(
        (r) => alive && setRows(Array.isArray(r) ? r : null),
        () => {},
      );
    return () => {
      alive = false;
    };
  }, []);

  const reload = useCallback(async () => {
    try {
      // Without the stored default the rows still show, marking "Use my settings".
      void accountApi()
        .then((a) => a.profilesDefaultGet())
        .then(setDefaultId, () => {});
      setProfiles(await profilesList());
    } catch (e) {
      setError(message(e));
    }
  }, []);

  // The button gives way to "Default", so focus moves to the row's name.
  const nameAfter = useRef<string | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs once the default is redrawn
  useEffect(() => {
    const name = nameAfter.current;
    nameAfter.current = null;
    if (name && document.activeElement === document.body) document.getElementById(name)?.focus();
  }, [defaultId]);
  const makeDefault = async (id: string, name: string) => {
    try {
      const a = await accountApi();
      await a.profilesDefaultSet(id);
      nameAfter.current = name;
      setDefaultId(await a.profilesDefaultGet());
    } catch (e) {
      setError(message(e));
    }
  };

  const newForm = (asAccount: boolean, agent?: string) => {
    setSelected(NEW);
    setAccount(asAccount);
    setNewAgent(agent);
    setFresh((n) => n + 1);
  };
  const newConnection = (agent: string) => newForm(false, agent);

  // A default whose connection is gone, or another agent's, reads as "Use my settings".
  const shownDefault = profiles.some((p) => p.id === defaultId && !agentOf(p))
    ? defaultId
    : INHERIT;

  const rowFor = (agent: string) => rows?.find((r) => r.id === agent) ?? null;
  const offSystem = (p: Profile) => {
    const agent = agentOf(p);
    return agent !== null && rows !== null && rowFor(agent)?.kind !== "folder";
  };
  const others = (rows ?? []).filter(
    (r) =>
      r.ready &&
      (r.kind === "own" || (r.kind === "folder" && !profiles.some((p) => agentOf(p) === r.id))),
  );

  useEffect(() => {
    reload();
  }, [reload]);

  const current = profiles.find((p) => p.id === selected) ?? null;

  const save = async (p: Profile, secret: string | null) => {
    try {
      await profileSave(p, secret);
      setError(null);
      setSelected(p.id);
      await reload();
      onChanged?.();
    } catch (e) {
      setError(message(e));
    }
  };

  const remove = async (id: string) => {
    try {
      await profileDelete(id);
      setError(null);
      setSelected(NEW);
      await reload();
      onChanged?.();
    } catch (e) {
      setError(message(e));
    }
  };

  return (
    <section className="profiles-panel" aria-label="Profiles">
      {error && <p role="alert">{error}</p>}
      <ul>
        {profiles.map((p, i) => (
          <li key={p.id}>
            <button
              type="button"
              id={`${rowId}-${i}`}
              className="profile-item"
              aria-current={selected === p.id || undefined}
              onClick={() => setSelected(p.id)}
            >
              {p.name}
            </button>
            {agentOf(p) && (
              <span className="profile-agent">
                {" "}
                (<code>{rowFor(agentOf(p) ?? "")?.command ?? agentOf(p)}</code>)
              </span>
            )}
            {offSystem(p) ? (
              <span className="settings-hint">{NOT_HERE}</span>
            ) : (
              (p.id === INHERIT || p.kind.type === "account" || agentOf(p)) && (
                <Suspense>
                  <AccountSignIn
                    connection={p.id}
                    place="row"
                    onSignedIn={reload}
                    onAddAccount={() => newForm(true)}
                    onNewConnection={newConnection}
                    describedBy={`${rowId}-${i}`}
                  />
                </Suspense>
              )
            )}
            {agentOf(p) ? null : p.id === shownDefault ? (
              <span className="profile-default">Default</span>
            ) : (
              <button
                type="button"
                className="profile-make-default"
                aria-describedby={`${rowId}-${i}`}
                onClick={() => makeDefault(p.id, `${rowId}-${i}`)}
              >
                Make default
              </button>
            )}
            {!agentOf(p) && <PlanLimitsSlot connection={p.id} kind={p.kind?.type} place="row" />}
            {p.id !== INHERIT && (
              <button
                type="button"
                className="profile-delete"
                aria-label={`Delete ${p.name}`}
                onClick={() => remove(p.id)}
              >
                ×
              </button>
            )}
          </li>
        ))}
      </ul>
      {others.length > 0 && (
        <section className="profiles-other-agents" aria-labelledby={groupId}>
          <h4 id={groupId}>Other agents</h4>
          <ul>
            {others.map((r) => (
              <li key={r.id}>
                <span id={`${groupId}-${r.id}`}>
                  <code>{r.command}</code>
                  {r.kind === "folder" && ": a folder of its own"}
                </span>
                {r.kind === "own" ? (
                  <Suspense>
                    <AccountSignIn
                      own={r.id}
                      place="row"
                      onSignedIn={reload}
                      onNewConnection={newConnection}
                      describedBy={`${groupId}-${r.id}`}
                    />
                  </Suspense>
                ) : (
                  <button
                    type="button"
                    className="dialog-button"
                    aria-describedby={`${groupId}-${r.id}`}
                    onClick={() => newConnection(r.id)}
                  >
                    New connection…
                  </button>
                )}
              </li>
            ))}
          </ul>
        </section>
      )}
      <Suspense>
        <AccountSignIn place="list" onSignedIn={reload} onNewConnection={newConnection} />
      </Suspense>
      <button type="button" className="dialog-button" onClick={() => newForm(false)}>
        New profile
      </button>
      {selected === INHERIT ? (
        <p className="settings-hint">Uses your agent's own settings.</p>
      ) : (
        <Suspense>
          <ProfileForm
            key={current ? selected : `${NEW}${fresh}`}
            profile={current}
            onSave={save}
            focusFirst={!current && fresh > 0}
            account={!current && account}
            rows={rows}
            agent={current ? undefined : newAgent}
            onNewConnection={newConnection}
          />
        </Suspense>
      )}
    </section>
  );
}
