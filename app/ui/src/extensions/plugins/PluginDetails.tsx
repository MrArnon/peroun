import { useEffect, useState } from "react";
import {
  type PluginDetails as Details,
  extPluginDetails,
  type Plugin,
  type PluginAction,
} from "../api";
import { DetailsFrame } from "../parts/DetailsFrame";
import type { Jobs } from "../parts/jobs";
import { PluginSwitch } from "./PluginRow";
import {
  actionScope,
  componentCounts,
  errorMessage,
  isManaged,
  keyed,
  kindLabel,
  plural,
  progress,
  SCOPE_PHRASE,
} from "./text";

type Props = {
  plugin: Plugin;
  folder: string | null;
  jobs: Jobs;
  pending?: PluginAction;
  onBack: () => void;
  onToggle: (plugin: Plugin) => void;
  onUpdate: (plugin: Plugin) => void;
  onUninstall: (plugin: Plugin) => void;
  onConfigure: (plugin: Plugin) => void;
};

type Loaded =
  { state: "loading" } | { state: "done"; details: Details } | { state: "failed"; message: string };

function Cost({ loaded }: { loaded: Loaded }) {
  if (loaded.state === "loading") return <>Loading…</>;
  if (loaded.state === "failed") return <span role="alert">{loaded.message}</span>;
  const { alwaysOn, components } = loaded.details;
  if (alwaysOn !== null) return <>{`about ${plural(alwaysOn, "token", "tokens")} every turn`}</>;
  return <>{components.length === 0 ? "Shown after install" : "Not reported"}</>;
}

export function PluginDetails(props: Props) {
  const { plugin: p, folder, jobs } = props;
  const [loaded, setLoaded] = useState<Loaded>({ state: "loading" });
  const managed = isManaged(p);
  const busy = props.pending !== undefined;
  const actionButton = (action: PluginAction, label: string, run: () => void) => (
    <button
      type="button"
      className="plg-button"
      aria-disabled={busy || undefined}
      aria-busy={props.pending === action || undefined}
      onClick={() => !busy && run()}
    >
      {props.pending === action ? progress(action) : label}
    </button>
  );

  useEffect(() => {
    let alive = true;
    setLoaded({ state: "loading" });
    jobs
      .run<Details>(() => extPluginDetails(p.id, folder))
      .then((o) => {
        if (!alive) return;
        if (o.ok) setLoaded({ state: "done", details: o.result });
        else {
          setLoaded({ state: "failed", message: errorMessage(o.error) });
          jobs.toast(errorMessage(o.error), "error");
        }
      });
    return () => {
      alive = false;
    };
  }, [p.id, folder, jobs]);

  const meta = [`from ${p.marketplace}`, p.version, SCOPE_PHRASE[p.scope]]
    .filter(Boolean)
    .join(" · ");
  const components = loaded.state === "done" ? loaded.details.components : [];

  return (
    <DetailsFrame title={p.name} backLabel="Back to plugins" onBack={props.onBack}>
      <div className="plg-line">
        <p className="plg-muted plg-grow">{meta}</p>
        <PluginSwitch plugin={p} pending={props.pending} onToggle={props.onToggle} />
      </div>
      {p.description && <p className="plg-text">{p.description}</p>}
      <dl className="plg-facts">
        <dt>Context cost</dt>
        <dd>
          <Cost loaded={loaded} />
        </dd>
        {components.length > 0 && (
          <>
            <dt>Adds</dt>
            <dd>
              <p>{componentCounts(components)}</p>
              <ul className="plg-parts" aria-label="Parts">
                {keyed(components, (c) => `${c.kind}\u0000${c.name}`).map(({ item: c, key }) => (
                  <li key={key}>
                    <span className="plg-muted">{kindLabel(c.kind)}</span> <span>{c.name}</span>
                    {c.tokens !== null && (
                      <span className="plg-muted">{` ~${plural(c.tokens, "token", "tokens")}`}</span>
                    )}
                  </li>
                ))}
              </ul>
            </dd>
          </>
        )}
        <dt>Problems</dt>
        <dd>
          {p.errors.length === 0 ? (
            "None"
          ) : (
            <ul className="plg-parts" aria-label="Problems">
              {keyed(p.errors, (e) => e).map(({ item, key }) => (
                <li key={key}>{item}</li>
              ))}
            </ul>
          )}
        </dd>
      </dl>
      <div className="plg-actions">
        {!managed && actionButton("update", "Update", () => props.onUpdate(p))}
        {actionScope(p.scope) &&
          actionButton("uninstall", "Uninstall…", () => props.onUninstall(p))}
        <button type="button" className="plg-button" onClick={() => props.onConfigure(p)}>
          Configure in a terminal
        </button>
      </div>
    </DetailsFrame>
  );
}
