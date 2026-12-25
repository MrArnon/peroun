import "./plugins.css";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  type ActionMessage,
  type AvailablePlugin,
  extAgentTerminal,
  extInstallInTerminal,
  extPluginAction,
  type Plugin,
  type PluginAction,
  type Scope,
} from "../api";
import type { PanelProps } from "../ExtensionsView";
import { ExtIcon } from "../icons";
import { AvailableList } from "./AvailableList";
import { InstallMenu } from "./InstallMenu";
import { PluginDetails } from "./PluginDetails";
import { PluginRow } from "./PluginRow";
import { ReloadBanner } from "./ReloadBanner";
import { actionScope, errorMessage, matches } from "./text";
import { type UninstallChoice, UninstallDialog } from "./UninstallDialog";
import { usePluginLists } from "./usePluginLists";

const COLS = 100;
const ROWS = 30;

type Notice = { id: string; name: string; scope: Scope; message: string };

const rowKey = (p: Plugin) => `${p.id}\u0000${p.scope}\u0000${p.projectPath ?? ""}`;

export function PluginsPanel({ folder, jobs, visible, onOpenTerminal }: PanelProps) {
  const lists = usePluginLists(folder, visible, jobs);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  const [details, setDetails] = useState<string | null>(null);
  const [uninstalling, setUninstalling] = useState<Plugin | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [changes, setChanges] = useState(0);
  const names = useRef(new Map<string, HTMLButtonElement>());
  const returnTo = useRef<string | null>(null);
  const search = useRef<HTMLInputElement>(null);
  const [shownFolder, setShownFolder] = useState(folder);
  if (shownFolder !== folder) {
    setShownFolder(folder);
    setDetails(null);
    setNotice(null);
  }

  const installed = lists.installed ?? [];
  const shown = installed.filter((p) => matches(query, p.name, p.description));
  const available = (lists.available ?? []).filter((p) => matches(query, p.name, p.description));
  const installedIds = useMemo(() => new Set(installed.map((p) => p.id)), [installed]);
  const opened = details === null ? null : (installed.find((p) => rowKey(p) === details) ?? null);

  useEffect(() => {
    if (details !== null && lists.installed !== null && opened === null) {
      setDetails(null);
      search.current?.focus();
    }
  }, [details, lists.installed, opened]);

  useEffect(() => {
    if (details !== null || returnTo.current === null) return;
    names.current.get(returnTo.current)?.focus();
    returnTo.current = null;
  }, [details]);

  const act = async (action: PluginAction, id: string, scope: Scope | undefined, name: string) => {
    const req = { action, id, ...(scope ? { scope } : {}), folder };
    const o = await jobs.run<ActionMessage>(() => extPluginAction(req));
    if (o.ok) {
      setNotice(null);
      setChanges((n) => n + 1);
      if (o.result?.message) jobs.toast(o.result.message);
      return;
    }
    if (o.error.code === "needsTerminal" && action === "install" && scope) {
      setNotice({ id, name, scope, message: o.error.message });
    } else if (o.error.code === "declined") jobs.toast("Cancelled");
    else jobs.toast(errorMessage(o.error), "error");
  };

  const toggle = async (p: Plugin) => {
    const key = rowKey(p);
    setBusy((b) => new Set([...b, key]));
    await act(p.enabled ? "disable" : "enable", p.id, actionScope(p.scope), p.name);
    setBusy((b) => new Set([...b].filter((k) => k !== key)));
  };

  const install = (a: AvailablePlugin, scope: Scope) => void act("install", a.id, scope, a.name);
  const update = (p: Plugin) => void act("update", p.id, actionScope(p.scope), p.name);

  const chooseUninstall = (p: Plugin, choice: UninstallChoice) => {
    setUninstalling(null);
    if (choice === "turnOff") void act("disable", p.id, "local", p.name);
    else void act("uninstall", p.id, actionScope(p.scope), p.name);
  };

  const openTerminal = async (start: () => Promise<string>, title: string, hint?: string) => {
    try {
      onOpenTerminal(await start(), title);
      if (hint) jobs.toast(hint);
    } catch (e) {
      jobs.toast(errorMessage(e), "error");
    }
  };

  const installInTerminal = (n: Notice) => {
    setNotice(null);
    void openTerminal(
      () => extInstallInTerminal(n.id, n.scope, folder, COLS, ROWS),
      `Install: ${n.name}`,
    );
  };

  const configure = (p: Plugin) =>
    void openTerminal(
      () => extAgentTerminal(folder, COLS, ROWS),
      "Agent",
      `In the terminal, type /plugin to configure ${p.name}.`,
    );

  const reloadDone = (hadFocus: boolean) => {
    setChanges(0);
    if (hadFocus) search.current?.focus();
  };

  const back = () => {
    returnTo.current = details;
    setDetails(null);
  };

  const messages = (
    <>
      {changes > 0 && <ReloadBanner key={changes} jobs={jobs} onDone={reloadDone} />}
      {notice && (
        <div className="plg-banner plg-alert">
          <p role="alert">{notice.message}</p>
          <div className="plg-banner-actions">
            <button type="button" className="plg-button" onClick={() => installInTerminal(notice)}>
              Install in a terminal
            </button>
          </div>
        </div>
      )}
    </>
  );

  const dialog = uninstalling && (
    <UninstallDialog
      plugin={uninstalling}
      onChoose={(choice) => chooseUninstall(uninstalling, choice)}
      onCancel={() => setUninstalling(null)}
    />
  );

  if (opened) {
    return (
      <div className="plg-panel">
        <PluginDetails
          plugin={opened}
          folder={folder}
          jobs={jobs}
          busy={busy.has(rowKey(opened))}
          onBack={back}
          onToggle={toggle}
          onUpdate={update}
          onUninstall={setUninstalling}
          onConfigure={configure}
        />
        {messages}
        {dialog}
      </div>
    );
  }

  return (
    <div className="plg-panel">
      <div className="plg-toolbar">
        <input
          ref={search}
          type="search"
          className="plg-search"
          aria-label="Search plugins"
          placeholder="Search plugins…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <button
          type="button"
          className="ext-icon-button"
          aria-label="Refresh plugins"
          title="Refresh plugins"
          onClick={lists.reload}
        >
          <ExtIcon name="refresh" />
        </button>
      </div>
      <p className="plg-status" role="status">
        {lists.loading ? "Loading…" : ""}
      </p>
      {lists.error && (
        <p className="plg-error" role="alert">
          {lists.error}
        </p>
      )}
      {messages}
      <h3 className="plg-heading">{`Installed · ${shown.length}`}</h3>
      <ul className="plg-list" aria-label="Installed plugins">
        {shown.map((p) => {
          const key = rowKey(p);
          return (
            <PluginRow
              key={key}
              plugin={p}
              busy={busy.has(key)}
              nameRef={(el) => {
                if (el) names.current.set(key, el);
                else names.current.delete(key);
              }}
              onToggle={toggle}
              onDetails={() => setDetails(key)}
              onUpdate={update}
              onUninstall={setUninstalling}
            />
          );
        })}
      </ul>
      {lists.installed !== null && shown.length === 0 && (
        <p className="plg-empty">
          {installed.length === 0 ? "No plugins installed." : "No plugins match."}
        </p>
      )}
      <div className="plg-available-head">
        <h3 className="plg-heading">
          {lists.available === null ? "Available" : `Available · ${available.length}`}
        </h3>
        <button type="button" className="plg-button" onClick={lists.loadAvailable}>
          {lists.available === null ? "Show available plugins" : "Refresh available plugins"}
        </button>
        <span className="plg-muted">This contacts the plugin directories.</span>
      </div>
      {lists.available !== null && (
        <AvailableList
          plugins={available}
          installedIds={installedIds}
          renderInstall={(a) => (
            <InstallMenu
              name={a.name}
              folderChosen={folder !== null}
              onInstall={(scope) => install(a, scope)}
            />
          )}
        />
      )}
      {dialog}
    </div>
  );
}
