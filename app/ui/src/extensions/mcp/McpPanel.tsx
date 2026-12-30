import "./mcp.css";
import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import { onPtyExit, ptyList } from "../../api";
import { recheckAll, reconnectEverywhere } from "../../workspace/mcpRecheck";
import {
  extHealthRemove,
  extHealthRun,
  extHealthSetInterval,
  extHealthSettings,
  extHealthWatch,
  extMcpList,
  extMcpLogin,
  extMcpRemove,
  type HealthCommand,
  type HealthResult,
  type HealthSettings,
  type McpList as McpListResult,
  onExtChanged,
  onExtJob,
  type RemoveMessage,
  type Scope,
} from "../api";
import type { ExtensionsViewProps, PanelProps } from "../ExtensionsView";
import { useAnnounce } from "../parts/announce";
import { McpAddForm } from "./McpAddForm";
import { McpDetails } from "./McpDetails";
import { McpList, TOOLBAR } from "./McpList";
import { ProblemRows } from "./ProblemRows";
import { badgeFor, type Check, checks, folderKey, type RemoveOutcome } from "./status";
import { useLive } from "./useLive";

type Settings = HealthSettings | null;
type View = { kind: "list" } | { kind: "details"; name: string } | { kind: "add" };
type Props = PanelProps & { onLiveStatus: ExtensionsViewProps["onLiveStatus"] };

// Literal sizes: terminals resize when they attach.
const COLS = 100;
const ROWS = 30;

// Calls `cb` once with the tab's exit code, also when it ended before the listener was in place.
const onTabEnd = (id: string, cb: (code: number | null) => void) => {
  let done = false;
  const end = (code: number | null) => {
    if (done) return;
    done = true;
    off.then(
      (stop) => stop(),
      () => {},
    );
    cb(code);
  };
  const off = onPtyExit((e) => e.id === id && end(e.code));
  off
    .then(ptyList)
    .then((tabs) => {
      const code = tabs.find((t) => t.id === id)?.exited;
      if (code !== undefined && code !== null) end(code);
    })
    .catch(() => {});
};

const messageOf = (e: unknown) => {
  const m = (e as { message?: unknown } | null)?.message;
  return typeof m === "string" && m ? m : null;
};

export function McpPanel({ folder, jobs, visible, onOpenTerminal, onLiveStatus }: Props) {
  const [, rerender] = useReducer((n: number) => n + 1, 0);
  const [view, setView] = useState<View>({ kind: "list" });
  const [settings, showSettings] = useState<HealthSettings | null>(null);
  // Read by handlers that may run before the next render.
  const settingsNow = useRef<HealthSettings | null>(null);
  const setSettings = useCallback((next: Settings | ((was: Settings) => Settings)) => {
    settingsNow.current = typeof next === "function" ? next(settingsNow.current) : next;
    showSettings(settingsNow.current);
  }, []);
  const settingsRead = useRef(false);
  const [checking, setChecking] = useState<string | null>(null);
  const [nowMs, setNowMs] = useState(() => Date.now());
  const live = useLive(visible, onLiveStatus);
  const announce = useAnnounce();
  const mine = useRef(new Set<string>());
  const watched = useRef<string | null>(null);
  const timed = useRef(new Map<string, string>());
  const backTo = useRef<string | null>(null);
  const shown = useRef(visible);
  shown.current = visible;
  // Opened details take focus unless the folder changed under a focus outside them.
  const quietOpen = useRef(false);
  const [shownFolder, setShownFolder] = useState(folder);
  if (shownFolder !== folder) {
    setShownFolder(folder);
    const inside = !!document.activeElement?.closest(".ext-details");
    quietOpen.current = !inside;
    // The add form's scope belongs to one folder; details are read again for the new one.
    if (view.kind === "add") {
      if (inside) backTo.current = TOOLBAR;
      setView({ kind: "list" });
    }
  }
  const key = folderKey(folder);
  const check = checks.get(key);
  const { refresh } = live;

  const store = useCallback((at: string, patch: Partial<Check>) => {
    const was = checks.get(at) ?? { servers: [], checkedAtMs: 0, health: [] };
    checks.set(at, { ...was, ...patch });
    setNowMs(Date.now());
    rerender();
  }, []);

  const readSettings = useCallback(
    () =>
      extHealthSettings().then(
        (s) => {
          settingsRead.current = true;
          setSettings(s);
          return s;
        },
        () => null,
      ),
    [setSettings],
  );

  // A failed read falls back to Off and is tried again the next time the tab is shown.
  useEffect(() => {
    if (!visible || settingsRead.current) return;
    let alive = true;
    readSettings().then((s) => {
      if (s || !alive) return;
      setSettings((was) => was ?? { intervalMinutes: 0, commands: {} });
      jobs.toast("Could not read the automatic checks setting.", "error");
    });
    return () => {
      alive = false;
    };
  }, [visible, jobs, readSettings, setSettings]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a folder change asks again.
  useEffect(() => {
    if (visible) void refresh();
  }, [visible, folder, refresh]);

  useEffect(() => {
    if (!visible) return;
    const id = setInterval(() => setNowMs(Date.now()), 30_000);
    return () => clearInterval(id);
  }, [visible]);

  useEffect(() => {
    if (!visible) return;
    watched.current = folderKey(folder);
    extHealthWatch(true, folder).catch(() => {});
    return () => {
      watched.current = null;
      extHealthWatch(false, null).catch(() => {});
    };
  }, [visible, folder]);

  useEffect(
    () =>
      onExtChanged((c) => {
        if (c.what === "mcp" && shown.current) void refresh();
      }),
    [refresh],
  );

  // The core starts timed checks for the watched folder; their results arrive as job events.
  // The folder is the one watched when the job was queued: it may change before the job ends.
  useEffect(
    () =>
      onExtJob((e) => {
        if (e.kind !== "mcpList" && e.kind !== "healthRun") return;
        if (e.state === "queued") {
          if (!mine.current.has(e.jobId) && watched.current !== null) {
            timed.current.set(e.jobId, watched.current);
          }
          return;
        }
        if (e.state !== "done" && e.state !== "failed") return;
        const at = timed.current.get(e.jobId);
        timed.current.delete(e.jobId);
        if (mine.current.delete(e.jobId) || e.state !== "done" || at === undefined) return;
        if (e.kind === "mcpList") {
          const r = e.result as McpListResult;
          store(at, { servers: r.servers, checkedAtMs: r.checkedAtMs });
        } else if (e.kind === "healthRun") {
          store(at, { health: e.result as HealthResult[] });
        }
      }),
    [store],
  );

  const track = (start: Promise<string>) =>
    start.then((id) => {
      mine.current.add(id);
      return id;
    });

  const checkNow = async () => {
    const f = folder;
    const at = folderKey(f);
    setChecking(at);
    recheckAll();
    void refresh();
    const list = await jobs.run<McpListResult>(() => track(extMcpList(f)));
    if (list.ok) store(at, { servers: list.result.servers, checkedAtMs: list.result.checkedAtMs });
    else jobs.toast(list.error.message, "error");
    const s = settingsRead.current ? settingsNow.current : await readSettings();
    if (s && Object.keys(s.commands).length > 0) {
      const health = await jobs.run<HealthResult[]>(() => track(extHealthRun(f)));
      if (health.ok) store(at, { health: health.result });
    }
    setChecking((c) => (c === at ? null : c));
    // The shown time ticks every minute, so only the end of this check is spoken.
    if (list.ok && shown.current) announce("Checked just now");
  };

  const saveInterval = (minutes: number) => {
    const before = settingsNow.current;
    setSettings((s) => (s ? { ...s, intervalMinutes: minutes } : s));
    extHealthSetInterval(minutes).catch(() => {
      setSettings(before);
      jobs.toast("Could not save the automatic checks setting.", "error");
    });
  };

  const setCommand = (server: string, command: HealthCommand | null) =>
    setSettings((s) => {
      if (!s) return s;
      const commands = { ...s.commands };
      if (command) commands[server] = command;
      else delete commands[server];
      return { ...s, commands };
    });

  // The agent's route ends signed in or not, so its end and a login's clean end reconnect.
  const signIn = async (
    name: string,
    at: string | null = folder,
    agent = false,
    onEnd?: (ok: boolean) => void,
  ) => {
    try {
      const opened = await (agent
        ? extMcpLogin(name, at, COLS, ROWS, true)
        : extMcpLogin(name, at, COLS, ROWS));
      onOpenTerminal(opened.ptyId, `Sign in: ${name}`);
      if (opened.hint) jobs.toast(opened.hint);
      onTabEnd(opened.ptyId, (code) => {
        const ok = opened.via === "agent" || code === 0;
        if (ok) void reconnectEverywhere(name);
        onEnd?.(ok);
      });
    } catch (e) {
      jobs.toast(messageOf(e) ?? `Could not open a sign-in terminal for ${name}.`, "error");
    }
  };

  const back = () => {
    backTo.current = view.kind === "details" ? view.name : TOOLBAR;
    setView({ kind: "list" });
  };

  const remove = async (
    name: string,
    scope: Scope | null,
    inKeychain: boolean,
    f: string | null = folder,
  ): Promise<RemoveOutcome> => {
    const out = await jobs.run<RemoveMessage>(() => extMcpRemove(name, scope, f, inKeychain));
    if (!out.ok) {
      if (out.error.code === "manyScopes") {
        return { kind: "manyScopes", message: out.error.message };
      }
      jobs.toast(out.error.code === "declined" ? "Cancelled" : out.error.message, "error");
      return { kind: "failed" };
    }
    // A note that saved values stayed behind must not fade unread.
    const said = out.result?.message?.trim() ?? "";
    jobs.toast(said || `Removed ${name}`, out.result?.keychain ? "error" : "info");
    extHealthRemove(name).then(
      () => setCommand(name, null),
      () => {},
    );
    const at = folderKey(f);
    const was = checks.get(at);
    if (was) store(at, { servers: was.servers.filter((s) => s.name !== name) });
    backTo.current = TOOLBAR;
    setView((v) => (v.kind === "details" && v.name === name ? { kind: "list" } : v));
    return { kind: "removed" };
  };

  if (view.kind === "add") {
    return (
      <McpAddForm
        folder={folder}
        jobs={jobs}
        onAdded={() => {
          backTo.current = TOOLBAR;
          setView({ kind: "list" });
        }}
        onBack={back}
      />
    );
  }

  if (view.kind === "details") {
    const name = view.name;
    const server = check?.servers.find((s) => s.name === name);
    return (
      <McpDetails
        key={`${name}\u0000${key}`}
        name={name}
        focusOnOpen={!quietOpen.current}
        folder={folder}
        jobs={jobs}
        badge={server ? badgeFor(server, live.rows, check?.health ?? []) : null}
        offByCheck={server?.status === "disabled"}
        live={live}
        command={settings?.commands[name]}
        health={check?.health.find((h) => h.server === name)}
        nowMs={nowMs}
        onCommand={(c) => setCommand(name, c)}
        onSignIn={() => signIn(name)}
        onRemove={(scope, inKeychain, at) => remove(name, scope, inKeychain, at)}
        onBack={back}
      />
    );
  }

  return (
    <>
      <ProblemRows servers={check?.servers ?? null} jobs={jobs} onSignIn={signIn} />
      <McpList
        folderKey={key}
        check={check}
        checking={checking === key}
        nowMs={nowMs}
        live={live.rows}
        interval={settings?.intervalMinutes ?? null}
        backTo={backTo}
        onCheck={checkNow}
        onAdd={() => setView({ kind: "add" })}
        onInterval={saveInterval}
        onDetails={(name) => {
          quietOpen.current = false;
          setView({ kind: "details", name });
        }}
        onSignIn={signIn}
        onRemove={(name, scope, inKeychain) => remove(name, scope, inKeychain)}
      />
    </>
  );
}
