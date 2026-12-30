import { lazy, Suspense, useCallback, useEffect, useId, useRef, useState } from "react";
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

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

type Props = { onChanged?: () => void };

export function ProfilesPanel({ onChanged }: Props) {
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [selected, setSelected] = useState<string>(NEW);
  const [fresh, setFresh] = useState(0);
  const [account, setAccount] = useState(false);
  const [defaultId, setDefaultId] = useState(INHERIT);
  const [error, setError] = useState<string | null>(null);
  const rowId = useId();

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

  const newForm = (asAccount: boolean) => {
    setSelected(NEW);
    setAccount(asAccount);
    setFresh((n) => n + 1);
  };

  // A default whose connection is gone reads as "Use my settings".
  const shownDefault = profiles.some((p) => p.id === defaultId) ? defaultId : INHERIT;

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
            {(p.id === INHERIT || p.kind.type === "account") && (
              <Suspense>
                <AccountSignIn
                  connection={p.id}
                  place="row"
                  onSignedIn={reload}
                  onAddAccount={() => newForm(true)}
                  describedBy={`${rowId}-${i}`}
                />
              </Suspense>
            )}
            {p.id === shownDefault ? (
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
            <PlanLimitsSlot connection={p.id} kind={p.kind?.type} place="row" />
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
          />
        </Suspense>
      )}
    </section>
  );
}
