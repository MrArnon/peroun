import type { Plugin, PluginAction } from "../api";
import { ActionsMenu } from "../parts/ActionsMenu";
import { StatusShape } from "../parts/StatusShape";
import { Switch } from "../parts/Switch";
import { actionScope, isManaged, progress, SCOPE_BADGE } from "./text";

type Props = {
  plugin: Plugin;
  pending?: PluginAction;
  nameRef: (el: HTMLButtonElement | null) => void;
  onToggle: (plugin: Plugin) => void;
  onDetails: (plugin: Plugin) => void;
  onUpdate: (plugin: Plugin) => void;
  onUninstall: (plugin: Plugin) => void;
};

export function pluginStatus(p: Plugin) {
  if (p.errors.length > 0) return { kind: "problem", text: "Problem" } as const;
  if (isManaged(p)) return { kind: "managed", text: "Managed" } as const;
  return p.enabled
    ? ({ kind: "ok", text: "On" } as const)
    : ({ kind: "off", text: "Off" } as const);
}

export function PluginSwitch({
  plugin,
  pending,
  onToggle,
}: Pick<Props, "plugin" | "pending" | "onToggle">) {
  return (
    <Switch
      checked={plugin.enabled}
      label={plugin.name}
      disabled={isManaged(plugin)}
      busy={pending === "enable" || pending === "disable"}
      locked={pending !== undefined}
      onChange={() => onToggle(plugin)}
    />
  );
}

export function PluginRow(props: Props) {
  const { plugin: p, pending } = props;
  const status = pluginStatus(p);
  const managed = isManaged(p);
  const busy = pending !== undefined;
  const items = [
    { label: "Details", onSelect: () => props.onDetails(p) },
    {
      label: pending === "update" ? progress("update") : "Update",
      disabled: busy,
      onSelect: () => props.onUpdate(p),
    },
  ];
  if (actionScope(p.scope))
    items.push({
      label: pending === "uninstall" ? progress("uninstall") : "Uninstall…",
      disabled: busy,
      onSelect: () => props.onUninstall(p),
    });
  return (
    <li className="plg-row">
      <div className="plg-line">
        <StatusShape kind={status.kind} text={status.text} showText={false} />
        <button
          ref={props.nameRef}
          type="button"
          className="plg-name plg-link"
          data-row-focus
          onClick={() => props.onDetails(p)}
        >
          {p.name}
        </button>
        <span className="plg-muted">{p.version ?? "—"}</span>
        <span className="plg-badge">{SCOPE_BADGE[p.scope]}</span>
        <span className="plg-end">
          <PluginSwitch plugin={p} pending={pending} onToggle={props.onToggle} />
          {!managed && <ActionsMenu label={`More actions for ${p.name}`} items={items} />}
        </span>
      </div>
      {pending ? (
        <p className="plg-sub">
          <StatusShape kind="busy" text={progress(pending)} />
        </p>
      ) : p.errors.length > 0 ? (
        <p className="plg-sub" data-tone="problem">
          {p.errors[0]}
        </p>
      ) : p.update ? (
        <p className="plg-sub">
          <StatusShape kind="attention" text={`Update to ${p.update}`} />
        </p>
      ) : managed ? null : (
        p.description && <p className="plg-sub plg-muted">{p.description}</p>
      )}
      {managed && <p className="plg-sub plg-muted">set by your organisation</p>}
    </li>
  );
}
