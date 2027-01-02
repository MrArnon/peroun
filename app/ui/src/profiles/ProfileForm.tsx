import { lazy, Suspense, useEffect, useId, useRef, useState } from "react";
import type { AgentAccountRow } from "../agent-types";
import type { Models, Profile, ProfileKind } from "../api";
import { useFieldText } from "../ui/field";
import { Icon } from "../ui/icons";

const AccountSignIn = lazy(() => import("./AccountSignIn"));

type KindType =
  | Exclude<ProfileKind["type"], "inherit" | "account" | "agentAccount">
  | "account:subscription"
  | "account:organization";

// Named by what each connection needs, never by a provider.
const KIND_LABEL: Record<KindType, string> = {
  anthropicApiKey: "API key",
  gateway: "Gateway URL",
  bedrock: "Cloud model service (region and credentials profile)",
  vertex: "Cloud model service (project and region)",
  "account:subscription": "Subscription account (default agent)",
  "account:organization": "Organization account, SSO (default agent)",
};

const ACCOUNT_HINT =
  "Starts with none of your own agent settings: no memory file, commands, skills, plugins or servers of yours. The project's own files still apply.";

// The stored keys stay as the agent names its tiers; only the labels are generic.
const MODEL_KEYS = ["opus", "sonnet", "haiku"] as const;

const TIER_LABEL: Record<(typeof MODEL_KEYS)[number], string> = {
  opus: "Large tier model",
  sonnet: "Medium tier model",
  haiku: "Small tier model",
};

type Props = {
  profile: Profile | null;
  onSave: (p: Profile, secret: string | null) => void;
  focusFirst?: boolean;
  // A new profile that starts on the subscription account kind.
  account?: boolean;
  // The agents' rows; none keeps the default agent's form.
  rows?: AgentAccountRow[] | null;
  // A new connection's agent, chosen elsewhere.
  agent?: string;
  onNewConnection?: (agent: string) => void;
};

const NOT_INSTALLED = "Not installed";
const FOLDER_LINE = "A folder of its own.";
const OWN_LINE = "Its own sign-in, one account, in your own setup.";
const OWN_FORM_LINE =
  "Peroun adds no connection for this agent: its sessions use its own sign-in and settings.";

const lowerFirst = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);

function optionText(r: AgentAccountRow): string {
  if (r.kind === "folder") return `${r.command}, a folder of its own`;
  if (r.kind === "own") return `${r.command}, its own sign-in, one account, in your own setup`;
  return r.command;
}

function reason(r: AgentAccountRow) {
  if (r.missing)
    return (
      <>
        <code>{r.command}</code>: needs <code>{r.missing}</code>
      </>
    );
  if (r.unavailable)
    return (
      <>
        <code>{r.command}</code>: {lowerFirst(r.unavailable)}
      </>
    );
  return null;
}

const blank = (v: string): string | null => (v.trim() === "" ? null : v.trim());

function newId(): string {
  return globalThis.crypto?.randomUUID?.() ?? `p-${Date.now().toString(36)}`;
}

function field(kind: ProfileKind, name: string): string {
  const v = (kind as Record<string, unknown>)[name];
  return typeof v === "string" ? v : "";
}

function initialType(kind: ProfileKind | undefined, account: boolean): KindType {
  if (kind?.type === "account") return `account:${kind.signIn}`;
  if (kind && kind.type !== "inherit" && kind.type !== "agentAccount") return kind.type;
  return account ? "account:subscription" : "anthropicApiKey";
}

export function ProfileForm({
  profile,
  onSave,
  focusFirst = false,
  account = false,
  rows,
  agent,
  onNewConnection,
}: Props) {
  const listed = (rows ?? []).filter((r) => r.unavailable !== NOT_INSTALLED);
  const savedAgent = profile?.kind?.type === "agentAccount" ? profile.kind.agent : null;
  const [agentId, setAgentId] = useState(() =>
    !profile && agent && listed.some((r) => r.id === agent && r.ready) ? agent : "",
  );
  const chosenAgent = savedAgent ?? agentId;
  const chosenRow = listed.find((r) => r.id === chosenAgent) ?? null;
  const mode: "default" | "folder" | "own" = savedAgent
    ? "folder"
    : chosenRow?.kind === "own"
      ? "own"
      : chosenRow?.kind === "folder"
        ? "folder"
        : "default";
  const showAgent = !profile && listed.length > 0;
  const reasons = listed.filter((r) => !r.ready && reason(r));
  const agentFieldId = useId();
  const reasonsId = useId();
  const kindLineId = useId();
  const agentField = useRef<HTMLSelectElement>(null);
  const [name, setName] = useState(profile?.name ?? "");
  const [type, setType] = useState<KindType>(() => initialType(profile?.kind, account));
  const [baseUrl, setBaseUrl] = useState(profile ? field(profile.kind, "baseUrl") : "");
  const [region, setRegion] = useState(profile ? field(profile.kind, "region") : "");
  const [awsProfile, setAwsProfile] = useState(profile ? field(profile.kind, "awsProfile") : "");
  const [projectId, setProjectId] = useState(profile ? field(profile.kind, "projectId") : "");
  const [models, setModels] = useState({
    opus: profile?.models?.opus ?? "",
    sonnet: profile?.models?.sonnet ?? "",
    haiku: profile?.models?.haiku ?? "",
  });
  const [defaultModel, setDefaultModel] = useState(profile?.defaultModel ?? "");
  const [advanced, setAdvanced] = useState(false);
  const advancedId = useId();
  const [secret, setSecret] = useState("");
  const [attempts, setAttempts] = useState(0);
  const form = useRef<HTMLFormElement>(null);
  const nameField = useRef<HTMLInputElement>(null);
  const savedId = useId();
  const headingId = useId();

  const forDefault = mode === "default";
  const needsKey = forDefault && (type === "anthropicApiKey" || type === "gateway");
  const show = attempts > 0;
  const nameMissing = name.trim() === "";
  const baseUrlMissing = forDefault && type === "gateway" && baseUrl.trim() === "";
  const regionMissing =
    forDefault && (type === "bedrock" || type === "vertex") && region.trim() === "";
  const projectMissing = forDefault && type === "vertex" && projectId.trim() === "";
  const valid = !nameMissing && !baseUrlMissing && !regionMissing && !projectMissing;

  const nameText = useFieldText(
    "Shown in the Profile menu when you start a session.",
    show && nameMissing ? "Enter a name for this profile." : null,
  );
  const typeText = useFieldText("Where the agent's requests go.", null);
  const baseUrlText = useFieldText(
    "The gateway's address, starting with https://.",
    show && baseUrlMissing ? "Enter the gateway's base URL." : null,
  );
  const regionText = useFieldText(
    "The cloud region that serves the models.",
    show && regionMissing ? "Enter a region." : null,
  );
  const awsText = useFieldText(
    "Optional. A named credentials profile from your cloud configuration.",
    null,
  );
  const projectText = useFieldText(
    "The cloud project that has the model service enabled.",
    show && projectMissing ? "Enter the project ID." : null,
  );
  const keyText = useFieldText(
    profile?.hasSecret
      ? "Kept in the system keychain and never shown again. Leave blank to keep the saved key."
      : "Kept in the system keychain and never shown again.",
    null,
    profile?.hasSecret ? savedId : undefined,
  );
  const defaultModelText = useFieldText(
    "Optional. A model id; leave blank for the provider's default.",
    null,
  );
  const modelsText = useFieldText(
    "Optional. The model id the gateway serves for each tier; leave blank for its default.",
    null,
  );
  const hasTiers = MODEL_KEYS.some((m) => models[m].trim() !== "");
  // Tiers saved for another connection stay visible so they can still be changed or cleared.
  const showAdvanced = type === "gateway" || hasTiers;

  // The agent field may arrive with the rows, after the name field had focus.
  useEffect(() => {
    if (!focusFirst) return;
    const at = document.activeElement;
    if (at && at !== nameField.current && form.current?.contains(at)) return;
    (showAgent ? agentField.current : nameField.current)?.focus();
  }, [focusFirst, showAgent]);

  useEffect(() => {
    if (attempts > 0) form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [attempts]);

  function build(): Profile {
    if (mode === "folder")
      return {
        id: profile?.id ?? newId(),
        name: name.trim(),
        kind: { type: "agentAccount", agent: chosenAgent },
        models: null,
        hasSecret: profile?.hasSecret ?? false,
      };
    let kind: ProfileKind;
    if (type === "gateway") kind = { type, baseUrl: baseUrl.trim() };
    else if (type === "bedrock")
      kind = { type, region: region.trim(), awsProfile: blank(awsProfile) };
    else if (type === "vertex") kind = { type, projectId: projectId.trim(), region: region.trim() };
    else if (type === "anthropicApiKey") kind = { type };
    else
      kind = {
        type: "account",
        signIn: type === "account:subscription" ? "subscription" : "organization",
      };
    const m: Models = {
      opus: blank(models.opus),
      sonnet: blank(models.sonnet),
      haiku: blank(models.haiku),
    };
    const chosen = blank(defaultModel);
    return {
      id: profile?.id ?? newId(),
      name: name.trim(),
      kind,
      models: m.opus || m.sonnet || m.haiku ? m : null,
      ...(chosen ? { defaultModel: chosen } : {}),
      hasSecret: profile?.hasSecret ?? false,
    };
  }

  return (
    <form
      ref={form}
      className="profile-form"
      aria-labelledby={profile ? undefined : headingId}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        if (!valid) {
          setAttempts((n) => n + 1);
          return;
        }
        onSave(build(), needsKey && secret !== "" ? secret : null);
        setSecret("");
      }}
    >
      {!profile && <h4 id={headingId}>New profile</h4>}
      {showAgent && (
        <div className="field">
          <label htmlFor={agentFieldId}>Agent</label>
          <select
            id={agentFieldId}
            ref={agentField}
            value={agentId}
            aria-describedby={
              [reasons.length > 0 ? reasonsId : "", chosenRow?.kind ? kindLineId : ""]
                .filter(Boolean)
                .join(" ") || undefined
            }
            onChange={(e) => setAgentId(e.target.value)}
          >
            <option value="">Default agent</option>
            {listed.map((r) => (
              <option key={r.id} value={r.id} disabled={!r.ready}>
                {optionText(r)}
              </option>
            ))}
          </select>
          {reasons.length > 0 && (
            <ul id={reasonsId} className="settings-hint">
              {reasons.map((r) => (
                <li key={r.id}>{reason(r)}</li>
              ))}
            </ul>
          )}
        </div>
      )}
      {savedAgent && (
        <p className="settings-hint">
          Agent: <code>{savedAgent}</code>
        </p>
      )}
      {chosenRow?.kind && (
        <p id={kindLineId} className="settings-hint">
          {chosenRow.kind === "folder" ? FOLDER_LINE : OWN_LINE} {chosenRow.why}
        </p>
      )}
      {mode === "own" && chosenRow ? (
        <>
          <p className="settings-hint">{OWN_FORM_LINE}</p>
          <Suspense>
            <AccountSignIn
              place="form"
              own={chosenRow.id}
              focus={{ to: "agent", id: chosenRow.id }}
              onNewConnection={onNewConnection}
            />
          </Suspense>
        </>
      ) : (
        <>
          <fieldset className="field-group">
            <legend>Profile</legend>
            <div className="field">
              <label>
                Name
                <input
                  ref={nameField}
                  value={name}
                  aria-required="true"
                  aria-invalid={nameText.invalid}
                  aria-describedby={nameText.describedBy}
                  onChange={(e) => setName(e.target.value)}
                />
              </label>
              {nameText.note}
            </div>
            <div className="field">
              <label>
                Connection
                <select
                  value={forDefault ? type : "subscription"}
                  aria-describedby={typeText.describedBy}
                  onChange={(e) => forDefault && setType(e.target.value as KindType)}
                >
                  {forDefault ? (
                    (Object.keys(KIND_LABEL) as KindType[]).map((k) => (
                      <option key={k} value={k}>
                        {KIND_LABEL[k]}
                      </option>
                    ))
                  ) : (
                    <option value="subscription">Subscription account</option>
                  )}
                </select>
              </label>
              {typeText.note}
            </div>
          </fieldset>
          {mode === "folder" && (
            <>
              <p className="settings-hint">
                Signs in to <code>{chosenAgent}</code> with a sign-in of its own in a folder of its
                own. Starts with none of your own settings for it.
              </p>
              {!profile ? (
                <p className="settings-hint">Save this connection, then sign in to it.</p>
              ) : chosenRow?.kind === "folder" ? (
                <Suspense>
                  <AccountSignIn
                    place="form"
                    connection={profile.id}
                    focus={{ to: "connection", id: profile.id }}
                    onNewConnection={onNewConnection}
                  />
                </Suspense>
              ) : null}
            </>
          )}
          {forDefault && (
            <>
              <fieldset className="field-group">
                <legend>Access</legend>
                {type.startsWith("account:") && (
                  <p className="settings-hint">
                    Signs in to the default agent, <code>claude</code>, with a sign-in of its own in
                    a folder of its own. {ACCOUNT_HINT}
                  </p>
                )}
                {type === "gateway" && (
                  <div className="field">
                    <label>
                      Base URL
                      <input
                        value={baseUrl}
                        aria-required="true"
                        aria-invalid={baseUrlText.invalid}
                        aria-describedby={baseUrlText.describedBy}
                        onChange={(e) => setBaseUrl(e.target.value)}
                      />
                    </label>
                    {baseUrlText.note}
                  </div>
                )}
                {(type === "bedrock" || type === "vertex") && (
                  <div className="field">
                    <label>
                      Region
                      <input
                        value={region}
                        aria-required="true"
                        aria-invalid={regionText.invalid}
                        aria-describedby={regionText.describedBy}
                        onChange={(e) => setRegion(e.target.value)}
                      />
                    </label>
                    {regionText.note}
                  </div>
                )}
                {type === "bedrock" && (
                  <div className="field">
                    <label>
                      Credentials profile
                      <input
                        value={awsProfile}
                        aria-describedby={awsText.describedBy}
                        onChange={(e) => setAwsProfile(e.target.value)}
                      />
                    </label>
                    {awsText.note}
                  </div>
                )}
                {type === "vertex" && (
                  <div className="field">
                    <label>
                      Project ID
                      <input
                        value={projectId}
                        aria-required="true"
                        aria-invalid={projectText.invalid}
                        aria-describedby={projectText.describedBy}
                        onChange={(e) => setProjectId(e.target.value)}
                      />
                    </label>
                    {projectText.note}
                  </div>
                )}
                {needsKey && (
                  <div className="field">
                    <label>
                      API key
                      <input
                        type="password"
                        autoComplete="off"
                        value={secret}
                        aria-describedby={keyText.describedBy}
                        onChange={(e) => setSecret(e.target.value)}
                      />
                    </label>
                    {profile?.hasSecret && (
                      <span id={savedId} className="field-saved">
                        Key saved
                      </span>
                    )}
                    {keyText.note}
                  </div>
                )}
              </fieldset>
              <fieldset className="field-group">
                <legend>Models</legend>
                <div className="field">
                  <label>
                    Default model
                    <input
                      value={defaultModel}
                      placeholder="Provider's default"
                      spellCheck={false}
                      autoComplete="off"
                      aria-describedby={defaultModelText.describedBy}
                      onChange={(e) => setDefaultModel(e.target.value)}
                    />
                  </label>
                  {defaultModelText.note}
                </div>
                {showAdvanced && (
                  <>
                    <button
                      type="button"
                      className="field-disclosure"
                      aria-expanded={advanced}
                      aria-controls={advanced ? advancedId : undefined}
                      onClick={() => setAdvanced((v) => !v)}
                    >
                      <Icon name={advanced ? "chevron-down" : "chevron-right"} />
                      Advanced
                    </button>
                    {advanced && (
                      <div id={advancedId} className="field-advanced">
                        {MODEL_KEYS.map((m) => (
                          <div className="field" key={m}>
                            <label>
                              {TIER_LABEL[m]}
                              <input
                                value={models[m]}
                                spellCheck={false}
                                autoComplete="off"
                                aria-describedby={modelsText.describedBy}
                                onChange={(e) =>
                                  setModels((cur) => ({ ...cur, [m]: e.target.value }))
                                }
                              />
                            </label>
                          </div>
                        ))}
                        {modelsText.note}
                      </div>
                    )}
                  </>
                )}
              </fieldset>
            </>
          )}
          {forDefault && showAgent && (
            <Suspense>
              <AccountSignIn
                place="form"
                focus={{ to: "default" }}
                onNewConnection={onNewConnection}
              />
            </Suspense>
          )}
          <div className="form-actions">
            <button type="submit" className="dialog-button" data-variant="primary">
              Save
            </button>
          </div>
        </>
      )}
    </form>
  );
}
