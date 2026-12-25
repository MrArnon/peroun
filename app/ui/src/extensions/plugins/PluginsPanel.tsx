import "./plugins.css";
import { useCallback, useDeferredValue, useEffect, useId, useMemo, useRef, useState } from "react";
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
import { StatusShape } from "../parts/StatusShape";
import { AvailableDetails } from "./AvailableDetails";
import { AvailableList } from "./AvailableList";
import { neighbour, useFocusRescue } from "./focusRescue";
import { InstallMenu } from "./InstallMenu";
import { MarketplaceFilter } from "./MarketplaceFilter";
import { PluginDetails } from "./PluginDetails";
import { PluginRow } from "./PluginRow";
import { ReloadBanner } from "./ReloadBanner";
import { actionScope, errorMessage, matches, progress } from "./text";
import { type UninstallChoice, UninstallDialog } from "./UninstallDialog";
import { usePluginLists } from "./usePluginLists";

const COLS = 100;
const ROWS = 30;

type Notice = { id: string; name: string; scope: Scope; message: string };
type Pending = { action: PluginAction; name: string };

const rowKey = (p: Plugin) => `${p.id}\u0000${p.scope}\u0000${p.projectPath ?? ""}`;
const installKey = (id: string) => `install\u0000${id}`;

export function PluginsPanel({ folder, jobs, visible, onOpenTerminal }: PanelProps) {
  const lists = usePluginLists(folder, visible, jobs);
  const [query, setQuery] = useState("");
  const [pending, setPending] = useState<ReadonlyMap<string, Pending>>(new Map());
  const running = useRef(new Set<string>());
  const [details, setDetails] = useState<string | null>(null);
  const [market, setMarket] = useState<string | null>(null);
  const [availOpen, setAvailOpen] = useState<string | null>(null);
  const [availReturn, setAvailReturn] = useState<string | null>(null);
  const clearAvailReturn = useCallback(() => setAvailReturn(null), []);
  const [uninstalling, setUninstalling] = useState<Plugin | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [opening, setOpening] = useState(false);
  const installing = useRef(false);
  const [changes, setChanges] = useState(0);
  const names = useRef(new Map<string, HTMLButtonElement>());
  const returnTo = useRef<string | null>(null);
  const search = useRef<HTMLInputElement>(null);
  const installedHeading = useRef<HTMLHeadingElement>(null);
  const availableHeading = useRef<HTMLHeadingElement>(null);
  const rescue = useFocusRescue();
  const root = useRef<HTMLDivElement>(null);
  const [panel, setPanel] = useState<HTMLDivElement | null>(null);
  const panelRef = useCallback((el: HTMLDivElement | null) => {
    root.current = el;
    setPanel(el);
  }, []);
  const noteId = useId();
  const [shownFolder, setShownFolder] = useState(folder);
  if (shownFolder !== folder) {
    setShownFolder(folder);
    setDetails(null);
    setAvailOpen(null);
    setNotice(null);
  }

  const installed = lists.installed ?? [];
  const shown = installed.filter((p) => matches(query, p.name, p.id, p.marketplace, p.description));
  const installedIds = useMemo(() => new Set(installed.map((p) => p.id)), [installed]);
  const opened = details === null ? null : (installed.find((p) => rowKey(p) === details) ?? null);

  const markets = useMemo(() => {
    const counts = new Map<string, number>();
    for (const p of lists.available ?? [])
      counts.set(p.marketplace, (counts.get(p.marketplace) ?? 0) + 1);
    return [...counts]
      .map(([name, count]) => ({ name, count }))
      .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
  }, [lists.available]);
  if (market !== null && lists.available !== null && !markets.some((m) => m.name === market)) {
    setMarket(null);
  }
  const deferredQuery = useDeferredValue(query);
  const available = useMemo(
    () =>
      (lists.available ?? []).filter(
        (p) =>
          (market === null || p.marketplace === market) &&
          matches(deferredQuery, p.name, p.id, p.marketplace, p.description),
      ),
    [lists.available, market, deferredQuery],
  );
  const openedAvail =
    availOpen === null ? null : (lists.available?.find((p) => p.id === availOpen) ?? null);

  useEffect(() => {
    if (availOpen !== null && openedAvail === null) {
      setAvailOpen(null);
      search.current?.focus();
    }
  }, [availOpen, openedAvail]);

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

  const act = async (
    key: string,
    action: PluginAction,
    id: string,
    scope: Scope | undefined,
    name: string,
  ) => {
    if (running.current.has(key)) return false;
    running.current.add(key);
    setPending((m) => new Map(m).set(key, { action, name }));
    try {
      const req = { action, id, ...(scope ? { scope } : {}), folder };
      const o = await jobs.run<ActionMessage>(() => extPluginAction(req));
      if (o.ok) {
        setNotice(null);
        setChanges((n) => n + 1);
        if (o.result?.message) jobs.toast(o.result.message);
        return true;
      }
      if (o.error.code === "needsTerminal" && action === "install" && scope) {
        setNotice({ id, name, scope, message: o.error.message });
      } else if (o.error.code === "declined") jobs.toast("Cancelled");
      else jobs.toast(errorMessage(o.error), "error");
      return false;
    } finally {
      running.current.delete(key);
      setPending((m) => {
        const next = new Map(m);
        next.delete(key);
        return next;
      });
    }
  };

  const toggle = (p: Plugin) =>
    void act(rowKey(p), p.enabled ? "disable" : "enable", p.id, actionScope(p.scope), p.name);

  const install = async (a: AvailablePlugin, scope: Scope, from: HTMLElement | null) => {
    rescue.arm(from, () => {
      const done = [...(root.current?.querySelectorAll<HTMLElement>("[data-installed]") ?? [])];
      return done.find((el) => el.dataset.installed === a.id) ?? availableHeading.current;
    });
    if (!(await act(installKey(a.id), "install", a.id, scope, a.name))) rescue.disarm();
  };
  const update = (p: Plugin) => void act(rowKey(p), "update", p.id, actionScope(p.scope), p.name);

  const chooseUninstall = (p: Plugin, choice: UninstallChoice) => {
    setUninstalling(null);
    if (choice === "turnOff") {
      void act(rowKey(p), "disable", p.id, "local", p.name);
      return;
    }
    const row = names.current.get(rowKey(p))?.closest("li");
    if (row)
      rescue.arm(
        row,
        neighbour(row, () => installedHeading.current ?? search.current),
      );
    void act(rowKey(p), "uninstall", p.id, actionScope(p.scope), p.name).then(
      (ok) => ok || rescue.disarm(),
    );
  };

  const openTerminal = async (start: () => Promise<string>, title: string, hint?: string) => {
    try {
      onOpenTerminal(await start(), title);
      if (hint) jobs.toast(hint);
    } catch (e) {
      jobs.toast(errorMessage(e), "error");
    }
  };

  // The core asks first; a refusal keeps the notice so the user can choose again.
  const installInTerminal = async (n: Notice, button: HTMLElement) => {
    if (installing.current) return;
    installing.current = true;
    setOpening(true);
    try {
      const pty = await extInstallInTerminal(n.id, n.scope, folder, COLS, ROWS);
      setNotice(null);
      onOpenTerminal(pty, `Install: ${n.name}`);
    } catch (e) {
      if ((e as { code?: unknown } | null)?.code === "declined") {
        jobs.toast("Cancelled");
        if (button.isConnected) button.focus();
      } else {
        setNotice(null);
        jobs.toast(errorMessage(e), "error");
      }
    } finally {
      installing.current = false;
      setOpening(false);
    }
  };

  const configure = (p: Plugin) =>
    void openTerminal(
      () => extAgentTerminal(folder, COLS, ROWS),
      "Agent",
      `In the terminal, type /plugin to configure ${p.name}.`,
    );

  const reloadDone = (hadFocus: boolean) => {
    setChanges(0);
    if (!hadFocus) return;
    const heading = root.current?.querySelector<HTMLElement>(".ext-details-title");
    (search.current ?? heading)?.focus();
  };

  const back = () => {
    returnTo.current = details;
    setDetails(null);
  };

  const backFromAvailable = () => {
    setAvailReturn(availOpen);
    setAvailOpen(null);
  };

  const renderInstall = (a: AvailablePlugin) => (
    <InstallMenu
      name={a.name}
      folderChosen={folder !== null}
      pending={pending.has(installKey(a.id))}
      onInstall={(scope, from) => void install(a, scope, from)}
    />
  );

  const working = [...pending.values()].map((w) => progress(w.action, w.name));
  const statusText = [...(lists.loading ? ["Loading…"] : []), ...working].join(" ");
  const statusLine = (
    <p className="plg-status" role="status">
      {working.length > 0 ? <StatusShape kind="busy" text={statusText} /> : statusText}
    </p>
  );

  const messages = (
    <>
      {changes > 0 && <ReloadBanner key={changes} jobs={jobs} onDone={reloadDone} />}
      {notice && (
        <div className="plg-banner plg-alert">
          <p role="alert">{notice.message}</p>
          <div className="plg-banner-actions">
            <button
              type="button"
              className="plg-button"
              aria-disabled={opening || undefined}
              aria-busy={opening || undefined}
              onClick={(e) => void installInTerminal(notice, e.currentTarget)}
            >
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
      <div ref={panelRef} className="plg-panel">
        <PluginDetails
          plugin={opened}
          folder={folder}
          jobs={jobs}
          pending={pending.get(rowKey(opened))?.action}
          onBack={back}
          onToggle={toggle}
          onUpdate={update}
          onUninstall={setUninstalling}
          onConfigure={configure}
        />
        {statusLine}
        {messages}
        {dialog}
      </div>
    );
  }

  if (openedAvail) {
    return (
      <div ref={panelRef} className="plg-panel">
        <AvailableDetails
          plugin={openedAvail}
          installed={openedAvail.installed || installedIds.has(openedAvail.id)}
          onBack={backFromAvailable}
          renderInstall={renderInstall}
        />
        {statusLine}
        {messages}
      </div>
    );
  }

  return (
    <div ref={panelRef} className="plg-panel">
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
      {statusLine}
      {lists.error && (
        <p className="plg-error" role="alert">
          {lists.error}
        </p>
      )}
      {messages}
      <h3 ref={installedHeading} tabIndex={-1} className="plg-heading">
        {`Installed · ${shown.length}`}
      </h3>
      <ul className="plg-list" aria-label="Installed plugins">
        {shown.map((p) => {
          const key = rowKey(p);
          return (
            <PluginRow
              key={key}
              plugin={p}
              pending={pending.get(key)?.action}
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
        <h3 ref={availableHeading} tabIndex={-1} className="plg-heading">
          {lists.available === null
            ? "Available"
            : `Available · ${available.length.toLocaleString("en-US")}`}
        </h3>
        {lists.available !== null && (
          <MarketplaceFilter value={market} options={markets} onChange={setMarket} />
        )}
        <button
          type="button"
          className="plg-button"
          aria-describedby={noteId}
          onClick={lists.loadAvailable}
        >
          {lists.available === null ? "Show available plugins" : "Refresh available plugins"}
        </button>
        <span id={noteId} className="plg-muted">
          This contacts the plugin directories.
        </span>
      </div>
      {lists.available !== null && panel && (
        <AvailableList
          plugins={available}
          installedIds={installedIds}
          renderInstall={renderInstall}
          scrollParent={panel}
          onOpen={setAvailOpen}
          focusId={availReturn}
          onFocused={clearAvailReturn}
        />
      )}
      {dialog}
    </div>
  );
}
