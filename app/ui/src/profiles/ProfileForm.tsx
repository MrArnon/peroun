import { useState } from "react";
import type { Models, Profile, ProfileKind } from "../api";

type KindType = Exclude<ProfileKind["type"], "inherit">;

const KIND_LABEL: Record<KindType, string> = {
  anthropicApiKey: "Anthropic API key",
  gateway: "Gateway",
  bedrock: "Amazon Bedrock",
  vertex: "Google Vertex AI",
};

type Props = { profile: Profile | null; onSave: (p: Profile, secret: string | null) => void };

const blank = (v: string): string | null => (v.trim() === "" ? null : v.trim());

function newId(): string {
  return globalThis.crypto?.randomUUID?.() ?? `p-${Date.now().toString(36)}`;
}

function field(kind: ProfileKind, name: string): string {
  const v = (kind as Record<string, unknown>)[name];
  return typeof v === "string" ? v : "";
}

export function ProfileForm({ profile, onSave }: Props) {
  const initial = profile?.kind.type ?? "anthropicApiKey";
  const [name, setName] = useState(profile?.name ?? "");
  const [type, setType] = useState<KindType>(initial === "inherit" ? "anthropicApiKey" : initial);
  const [baseUrl, setBaseUrl] = useState(profile ? field(profile.kind, "baseUrl") : "");
  const [region, setRegion] = useState(profile ? field(profile.kind, "region") : "");
  const [awsProfile, setAwsProfile] = useState(profile ? field(profile.kind, "awsProfile") : "");
  const [projectId, setProjectId] = useState(profile ? field(profile.kind, "projectId") : "");
  const [models, setModels] = useState({
    opus: profile?.models?.opus ?? "",
    sonnet: profile?.models?.sonnet ?? "",
    haiku: profile?.models?.haiku ?? "",
  });
  const [secret, setSecret] = useState("");

  const needsKey = type === "anthropicApiKey" || type === "gateway";

  function build(): Profile {
    let kind: ProfileKind;
    if (type === "gateway") kind = { type, baseUrl: baseUrl.trim() };
    else if (type === "bedrock")
      kind = { type, region: region.trim(), awsProfile: blank(awsProfile) };
    else if (type === "vertex") kind = { type, projectId: projectId.trim(), region: region.trim() };
    else kind = { type };
    const m: Models = {
      opus: blank(models.opus),
      sonnet: blank(models.sonnet),
      haiku: blank(models.haiku),
    };
    return {
      id: profile?.id ?? newId(),
      name: name.trim(),
      kind,
      models: m.opus || m.sonnet || m.haiku ? m : null,
      hasSecret: profile?.hasSecret ?? false,
    };
  }

  const valid =
    name.trim() !== "" &&
    (type !== "gateway" || baseUrl.trim() !== "") &&
    (type !== "bedrock" || region.trim() !== "") &&
    (type !== "vertex" || (region.trim() !== "" && projectId.trim() !== ""));

  return (
    <form
      className="profile-form"
      onSubmit={(e) => {
        e.preventDefault();
        if (!valid) return;
        onSave(build(), needsKey && secret !== "" ? secret : null);
        setSecret("");
      }}
    >
      <label>
        Name
        <input value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      <label>
        Connection
        <select value={type} onChange={(e) => setType(e.target.value as KindType)}>
          {(Object.keys(KIND_LABEL) as KindType[]).map((k) => (
            <option key={k} value={k}>
              {KIND_LABEL[k]}
            </option>
          ))}
        </select>
      </label>
      {type === "gateway" && (
        <label>
          Base URL
          <input value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)} />
        </label>
      )}
      {(type === "bedrock" || type === "vertex") && (
        <label>
          Region
          <input value={region} onChange={(e) => setRegion(e.target.value)} />
        </label>
      )}
      {type === "bedrock" && (
        <label>
          AWS profile
          <input value={awsProfile} onChange={(e) => setAwsProfile(e.target.value)} />
        </label>
      )}
      {type === "vertex" && (
        <label>
          Project ID
          <input value={projectId} onChange={(e) => setProjectId(e.target.value)} />
        </label>
      )}
      {needsKey && (
        <>
          <label>
            API key
            <input
              type="password"
              autoComplete="off"
              value={secret}
              onChange={(e) => setSecret(e.target.value)}
            />
          </label>
          {profile?.hasSecret && <span>Key saved</span>}
        </>
      )}
      {(["opus", "sonnet", "haiku"] as const).map((m) => (
        <label key={m}>
          {`${m[0]?.toUpperCase()}${m.slice(1)} model`}
          <input
            value={models[m]}
            onChange={(e) => setModels((cur) => ({ ...cur, [m]: e.target.value }))}
          />
        </label>
      ))}
      <button type="submit" disabled={!valid}>
        Save
      </button>
    </form>
  );
}
