import type { ReactNode } from "react";
import type { McpServer } from "../api";
import { ActionsMenu } from "../parts/ActionsMenu";
import { StatusShape } from "../parts/StatusShape";
import {
  APPROVE_HINT,
  ago,
  type Badge,
  isWeb,
  NOT_TRUSTED,
  pluginOf,
  SCOPE_BADGE,
  sessionsText,
  TRANSPORT,
} from "./status";

type Props = {
  server: McpServer;
  badge: Badge;
  checkedAtMs: number;
  nowMs: number;
  nameRef: (el: HTMLButtonElement | null) => void;
  onDetails: () => void;
  onSignIn: () => void;
  onRemove: () => void;
  /** Shown at the end of the row, such as a remove confirmation. */
  children?: ReactNode;
};

function secondLine(badge: Badge, checkedAtMs: number, nowMs: number): string {
  const parts: string[] = [];
  if (badge.status === "notChecked" && badge.source === "check") return `: ${NOT_TRUSTED}`;
  const detail = badge.status === "failed" || badge.source === "health" ? badge.detail : null;
  if (detail) parts.push(`: ${detail}`);
  const where =
    badge.source === "live" ? sessionsText(badge.sessions) : `checked ${ago(checkedAtMs, nowMs)}`;
  return `${parts.join("")} · ${where}`;
}

export function McpRow({
  server,
  badge,
  checkedAtMs,
  nowMs,
  nameRef,
  onDetails,
  onSignIn,
  onRemove,
  children,
}: Props) {
  const needsSignIn = badge.status === "needsAuth";
  const scope = server.scope ? SCOPE_BADGE[server.scope] : undefined;
  const items = [{ label: "Details", onSelect: onDetails }];
  if (!server.readOnly) {
    if (needsSignIn || isWeb(server.transport))
      items.push({ label: "Sign in", onSelect: onSignIn });
    items.push({ label: "Remove…", onSelect: onRemove });
  }
  const owner = !server.readOnly
    ? null
    : server.scope === "plugin"
      ? `from plugin ${pluginOf(server.name)}`
      : "set by your organisation";

  return (
    <li className="mcp-row">
      <div className="mcp-row-head">
        <button ref={nameRef} type="button" className="mcp-name" onClick={onDetails}>
          {server.name}
        </button>
        <span className="mcp-target">
          {TRANSPORT[server.transport]} · {server.target}
        </span>
        {scope && <span className="mcp-scope">{scope}</span>}
        <ActionsMenu label={`More actions for ${server.name}`} items={items} />
      </div>
      {owner && <span className="mcp-owner">{owner}</span>}
      <div className="mcp-row-line">
        <span>
          <StatusShape kind={badge.kind} text={badge.text} />
          {secondLine(badge, checkedAtMs, nowMs)}
        </span>
        {badge.status === "needsApproval" && <span className="mcp-hint">{APPROVE_HINT}</span>}
        {needsSignIn && !server.readOnly && (
          <button type="button" className="dialog-button" onClick={onSignIn}>
            Sign in
          </button>
        )}
      </div>
      {children}
    </li>
  );
}
