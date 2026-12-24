import { execFile } from "node:child_process";
import { query } from "@anthropic-ai/claude-agent-sdk";
import type { AgentBackend, AgentSession } from "../backend.js";
import {
  type AgentEvent,
  isEffortLevel,
  isPermissionMode,
  type ModelOption,
  type PermissionMode,
  type StartParams,
} from "../protocol.js";
import { createDeltaBuffer } from "./deltas.js";
import { blankedNames, childEnv } from "./env.js";
import { commandList, createMapState, forgetWindow, mapMessage } from "./map.js";
import { createRequestBridge } from "./requests.js";
import {
  clampEffort,
  modelOverride,
  type ReadSettings,
  SETTINGS_READ_TIMEOUT_MS,
  type SettingsSnapshot,
  UNKNOWN_SETTINGS,
  within,
} from "./settings.js";

type SdkQuery = AsyncIterable<unknown> & {
  interrupt(): Promise<void>;
  setPermissionMode(mode: PermissionMode): Promise<void>;
  supportedCommands?(): Promise<unknown[]>;
  supportedModels?(): Promise<unknown[]>;
  setModel?(model?: string): Promise<void>;
  applyFlagSettings?(settings: { effortLevel?: string }): Promise<void>;
  getSettings?(): Promise<unknown>;
  close(): void;
};

export type QueryFn = (args: { prompt: AsyncIterable<unknown>; options: object }) => SdkQuery;

const MIN_SETTINGS_ON_STDIN = [2, 1, 327];

export type VersionFn = (claudePath: string) => Promise<string | null>;

const VERSION_TIMEOUT_MS = 10_000;

// The own timer resolves even when a grandchild keeps the pipes open after the kill.
export function claudeVersion(
  claudePath: string,
  timeoutMs = VERSION_TIMEOUT_MS,
): Promise<string | null> {
  return new Promise((resolve) => {
    let settled = false;
    const finish = (v: string | null) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve(v);
    };
    let child: ReturnType<typeof execFile> | undefined;
    const timer = setTimeout(() => {
      child?.kill("SIGKILL");
      child?.stdout?.destroy();
      child?.stderr?.destroy();
      finish(null);
    }, timeoutMs);
    try {
      child = execFile(
        claudePath,
        ["--version"],
        { timeout: timeoutMs, killSignal: "SIGKILL", maxBuffer: 64 * 1024, windowsHide: true },
        (err, stdout) => finish(err ? null : String(stdout).trim()),
      );
    } catch {
      finish(null);
    }
  });
}

function tooOld(version: string | null): boolean {
  const m = version?.match(/(\d+)\.(\d+)\.(\d+)/);
  if (!m) return false;
  const got = [Number(m[1]), Number(m[2]), Number(m[3])];
  for (let i = 0; i < 3; i++) {
    const want = MIN_SETTINGS_ON_STDIN[i] ?? 0;
    if ((got[i] ?? 0) !== want) return (got[i] ?? 0) < want;
  }
  return false;
}

function checkMode(mode: unknown): PermissionMode {
  if (!isPermissionMode(mode)) throw new Error(`Permission mode not allowed: ${String(mode)}`);
  return mode;
}

const MODE_LABELS: Record<string, string> = {
  auto: "Auto",
  plan: "Plan",
  acceptEdits: "Accept edits",
  default: "Manual",
  dontAsk: "Don't ask",
};

const label = (mode: string) => MODE_LABELS[mode] ?? mode;

function unavailableReason(requested: string, actual: string): string {
  const started = actual ? `started in ${label(actual)}` : "started in the mode from your settings";
  return `${label(requested)} is not available for this session, so it ${started}. Your account, the model or an organisation policy can turn it off.`;
}

type Dict = Record<string, unknown>;

const isDict = (v: unknown): v is Dict => typeof v === "object" && v !== null;

function modelRows(list: unknown): ModelOption[] {
  return (Array.isArray(list) ? list : []).filter(isDict).flatMap((m) => {
    if (typeof m.value !== "string" || m.value === "") return [];
    const levels = Array.isArray(m.supportedEffortLevels) ? m.supportedEffortLevels : [];
    const row: ModelOption = {
      value: m.value,
      displayName: typeof m.displayName === "string" && m.displayName ? m.displayName : m.value,
      description: typeof m.description === "string" ? m.description : "",
      effortLevels: levels.filter(isEffortLevel),
    };
    if (typeof m.resolvedModel === "string" && m.resolvedModel) row.resolvedModel = m.resolvedModel;
    return [row];
  });
}

const named = (v: unknown): string | null => (typeof v === "string" && v ? v : null);

const profileMode = (settings: object | undefined): string | null => {
  const permissions = isDict(settings) ? settings.permissions : undefined;
  const mode = isDict(permissions) ? permissions.defaultMode : undefined;
  return typeof mode === "string" ? mode : null;
};

const applied = (answer: unknown): Dict => {
  const value = isDict(answer) ? answer.applied : undefined;
  return isDict(value) ? value : {};
};

const noSettings: ReadSettings = async () => UNKNOWN_SETTINGS;

// The agent may report the resolved id of an alias it lists, so both spellings match the row.
// Several rows can share that id; the row already shown, then a named row, wins over the
// agent's "default" row, so a pick is not shown as the default after the first turn.
function currentModel(model: string, rows: ModelOption[], shown: string | null): string | null {
  if (!model) return null;
  const exact = rows.find((r) => r.value === model);
  if (exact) return exact.value;
  const twins = rows.filter((r) => r.resolvedModel === model);
  return (
    (twins.find((r) => r.value === shown) ?? twins.find((r) => r.value !== "default") ?? twins[0])
      ?.value ?? model
  );
}

function createInputQueue() {
  const items: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let ended = false;
  return {
    push(m: unknown) {
      if (ended) return;
      if (waiter) {
        const w = waiter;
        waiter = undefined;
        w({ value: m, done: false });
      } else items.push(m);
    },
    end() {
      ended = true;
      const w = waiter;
      waiter = undefined;
      w?.({ value: undefined, done: true });
    },
    iterable: {
      [Symbol.asyncIterator]() {
        return {
          next: (): Promise<IteratorResult<unknown>> => {
            if (items.length > 0) return Promise.resolve({ value: items.shift(), done: false });
            if (ended) return Promise.resolve({ value: undefined, done: true });
            return new Promise((resolve) => {
              waiter = resolve;
            });
          },
        };
      },
    } as AsyncIterable<unknown>,
  };
}

/**
 * `readSettings` and `processEnv` feed only what the pills show before the first turn. Their
 * defaults read nothing, so a test never sees the real user's settings or environment; the
 * sidecar's entry point passes the real ones.
 */
export function createClaudeBackend(
  queryFn: QueryFn = query as unknown as QueryFn,
  versionFn: VersionFn = claudeVersion,
  readSettings: ReadSettings = noSettings,
  processEnv: NodeJS.ProcessEnv = {},
): AgentBackend {
  return {
    async start(p: StartParams, sink: (e: AgentEvent) => void): Promise<AgentSession> {
      const emit = createDeltaBuffer(sink).push;
      const requested = p.permissionMode === undefined ? undefined : checkMode(p.permissionMode);
      if (p.settings || p.stripAuthEnv) {
        const version = await versionFn(p.claudePath);
        const numeric = version?.match(/\d+\.\d+\.\d+/)?.[0];
        if (p.stripAuthEnv && !numeric) {
          throw new Error(
            "Could not determine the agent CLI version; connection profiles need 2.1.327 or newer",
          );
        }
        if (tooOld(version)) {
          throw new Error(
            `Agent CLI ${numeric} is too old for connection profiles; update to 2.1.327 or newer`,
          );
        }
      }
      const bridge = createRequestBridge(emit);
      const input = createInputQueue();
      let closed = false;
      const emitClosed = (reason: string) => {
        if (closed) return;
        closed = true;
        bridge.cancelAll();
        input.end();
        emit({ kind: "closed", reason });
      };

      const assertOpen = () => {
        if (closed) throw new Error("session is closed");
      };

      const envOptions = {
        extra: p.env,
        profile: p.stripAuthEnv === true,
        blanked: blankedNames(p.settings),
        keep: p.keepEnv,
      };
      const options = {
        pathToClaudeCodeExecutable: p.claudePath,
        settingSources: ["user", "project", "local"],
        cwd: p.cwd,
        includePartialMessages: true,
        canUseTool: bridge.canUseTool,
        // A person answers every request here, so a call auto mode cannot check is asked, not refused.
        askWhenAutoModeCannotCheck: true,
        env: childEnv(envOptions),
        ...(p.resumeId ? { resume: p.resumeId } : {}),
        ...(requested ? { permissionMode: requested } : {}),
        ...(p.settings ? { settings: p.settings, settingsDelivery: "initialize" } : {}),
      };
      const state = createMapState();
      let modeChecked = requested === undefined;
      const q = queryFn({ prompt: input.iterable, options });

      let commandsAsked = 0;
      // Asked when the session opens, before any prompt; the agent answers without the model.
      const announceCommands = async () => {
        if (typeof q.supportedCommands !== "function") return;
        const asked = ++commandsAsked;
        try {
          const commands = commandList(await q.supportedCommands());
          if (!closed && asked === commandsAsked) emit({ kind: "commands", commands });
        } catch (err) {
          if (closed) return;
          console.error(
            `sidecar: could not list commands (${err instanceof Error ? err.name : "unknown error"})`,
          );
        }
      };
      void announceCommands();

      let rows: ModelOption[] | null = null;
      // What the agent reported or was asked for; until then, the local guesses below.
      let reportedModel: string | null = null;
      let reportedEffort: string | null | undefined;
      let effortFromReady = false;
      let agentModel: string | null | undefined;
      let agentEffort: string | null = null;
      let snapshot: SettingsSnapshot = UNKNOWN_SETTINGS;
      const settings = isDict(p.settings) ? p.settings : {};
      const profileEnv = isDict(settings.env) ? settings.env : {};
      // Only this one variable is read from the agent's environment, and only a model id leaves.
      const childModel = modelOverride(childEnv(envOptions, processEnv).ANTHROPIC_MODEL);
      // ANTHROPIC_MODEL outranks the `model` setting; the profile's own env sits above the
      // settings files' env, which sits above the agent's start environment.
      const overrideModel = (): string | null | undefined => {
        if ("ANTHROPIC_MODEL" in profileEnv) return modelOverride(profileEnv.ANTHROPIC_MODEL);
        if (snapshot.envModel !== undefined) return snapshot.envModel;
        return childModel;
      };
      let current: string | null = null;
      let effort: string | null = null;
      const resolveCurrent = (list: ModelOption[]): string | null => {
        if (reportedModel) return currentModel(reportedModel, list, current);
        const override = agentModel !== undefined ? agentModel : overrideModel();
        // An override that is not a model id hides which model runs.
        if (override === null) return null;
        const model = override ?? named(settings.model) ?? snapshot.model;
        if (model) return currentModel(model, list, current);
        return list.some((r) => r.value === "default") ? "default" : null;
      };
      const wantedEffort = (): string | null =>
        reportedEffort !== undefined
          ? reportedEffort
          : (agentEffort ??
            (isEffortLevel(settings.effortLevel) ? settings.effortLevel : null) ??
            snapshot.effort);
      const resolveEffort = (list: ModelOption[], model: string | null): string | null => {
        const row = list.find((r) => r.value === model);
        // A model that offers no levels takes none.
        if (row && row.effortLevels.length === 0) return null;
        return clampEffort(wantedEffort(), row?.effortLevels ?? []);
      };
      // The agent's own clamping is not documented to match, so a clamped level is applied, and
      // the level shown is the one that runs. The agent's own report is never second-guessed.
      const applyClamped = (level: string | null) => {
        const wanted = wantedEffort();
        if (level === null || wanted === null || level === wanted || effortFromReady) return;
        if (typeof q.applyFlagSettings !== "function" || closed) return;
        reportedEffort = level;
        q.applyFlagSettings({ effortLevel: level }).catch((err) => {
          console.error(
            `sidecar: could not apply the effort level (${err instanceof Error ? err.name : "unknown error"})`,
          );
        });
      };
      const emitModels = () => {
        if (!rows || closed) return;
        const models = rows.map((r) => ({ ...r }));
        emit({ kind: "models", models, current, effort });
      };
      const updateModels = (always = false) => {
        if (!rows) return;
        const next = resolveCurrent(rows);
        const level = resolveEffort(rows, next);
        applyClamped(level);
        if (!always && next === current && level === effort) return;
        current = next;
        effort = level;
        emitModels();
      };
      // Asked when the session opens, so a model can be chosen for the first prompt. The SDK
      // answers from the agent's initialize reply, which it receives anyway; the model is not
      // called.
      const announceModels = async () => {
        if (typeof q.supportedModels !== "function") return;
        try {
          rows = modelRows(await q.supportedModels());
          updateModels(true);
        } catch {
          rows = null;
        }
      };
      void announceModels();
      // Init frames carry the session's current model and effort; the newest one wins.
      const onReady = (model: string, m: unknown) => {
        reportedModel = model || null;
        if (isDict(m) && "effort" in m) {
          reportedEffort = isEffortLevel(m.effort) ? m.effort : null;
          effortFromReady = true;
        }
        updateModels();
      };

      // The init frame comes only with the first turn; until then the pills show what the
      // settings files and the agent's applied settings say. Neither read calls the model.
      let readyArrived = false;
      let settingsModeSent = false;
      const announceSettingsMode = (mode: string | null) => {
        if (!mode || settingsModeSent || requested || closed || readyArrived) return;
        settingsModeSent = true;
        emit({ kind: "settingsMode", mode });
      };
      const fromProfile = profileMode(p.settings);
      if (fromProfile) queueMicrotask(() => announceSettingsMode(fromProfile));
      void within(() => readSettings(p.cwd), SETTINGS_READ_TIMEOUT_MS, UNKNOWN_SETTINGS).then(
        (read) => {
          if (closed) return;
          snapshot = read;
          if (!fromProfile) announceSettingsMode(read.mode);
          updateModels();
        },
      );
      if (typeof q.getSettings === "function") {
        const getSettings = q.getSettings.bind(q);
        void within(getSettings, SETTINGS_READ_TIMEOUT_MS, null).then((answer) => {
          if (closed) return;
          const agent = applied(answer);
          agentEffort = isEffortLevel(agent.effort) ? agent.effort : null;
          agentModel = modelOverride(agent.model);
          updateModels();
        });
      }

      void (async () => {
        try {
          for await (const m of q) {
            if (closed) break;
            for (const e of mapMessage(m, state)) {
              // A pushed list is newer than any answer still on its way.
              if (e.kind === "commands") commandsAsked++;
              if (e.kind === "ready") readyArrived = true;
              emit(e);
              if (e.kind !== "ready") continue;
              void announceCommands();
              onReady(e.model, m);
              if (modeChecked) continue;
              modeChecked = true;
              if (requested && e.permissionMode !== requested) {
                emit({
                  kind: "modeUnavailable",
                  requested,
                  actual: e.permissionMode,
                  reason: unavailableReason(requested, e.permissionMode),
                });
              }
            }
          }
          emitClosed("session ended");
        } catch (err) {
          if (closed) return;
          const message = err instanceof Error ? err.message : String(err);
          emit({ kind: "error", message });
          emitClosed(message);
        }
      })();

      return {
        async prompt(text) {
          assertOpen();
          input.push({
            type: "user",
            message: { role: "user", content: text },
            parent_tool_use_id: null,
            origin: { kind: "human" },
          });
        },
        async interrupt() {
          assertOpen();
          bridge.cancelAll();
          await q.interrupt();
        },
        async setMode(mode) {
          const allowed = checkMode(mode);
          assertOpen();
          modeChecked = true;
          await q.setPermissionMode(allowed);
          state.mode = allowed;
          emit({ kind: "modeChanged", mode: allowed });
        },
        async setModel(model) {
          assertOpen();
          if (typeof q.setModel !== "function") throw new Error("The agent cannot change models");
          await q.setModel(model);
          for (const e of forgetWindow(state)) emit(e);
          reportedModel = model || null;
          // The user moved on from the reported model, so a level it lacks is applied clamped.
          effortFromReady = false;
          updateModels(true);
        },
        async setEffort(level) {
          if (!isEffortLevel(level)) throw new Error(`Effort level not allowed: ${String(level)}`);
          assertOpen();
          if (typeof q.applyFlagSettings !== "function") {
            throw new Error("The agent cannot change the effort level");
          }
          await q.applyFlagSettings({ effortLevel: level });
          reportedEffort = level;
          effortFromReady = false;
          updateModels(true);
        },
        respond: (id, r) => bridge.respond(id, r),
        async close() {
          if (closed) return;
          bridge.cancelAll();
          input.end();
          q.close();
          emitClosed("closed by user");
        },
      };
    },
  };
}
