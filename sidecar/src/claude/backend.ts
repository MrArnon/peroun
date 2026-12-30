import { execFile } from "node:child_process";
import { forkSession, getSessionMessages, query } from "@anthropic-ai/claude-agent-sdk";
import { agentEnv } from "../acp/limits.js";
import type { AgentBackend, AgentSession } from "../backend.js";
import {
  type AgentEvent,
  isEffortLevel,
  isPermissionMode,
  type ModelOption,
  type PermissionMode,
  type StartParams,
} from "../protocol.js";
import { accountSignal } from "./accountSignal.js";
import { forkBefore, type SessionEntry, type SessionFns, toRewindResult } from "./checkpoints.js";
import { userContent } from "./content.js";
import { createDeltaBuffer } from "./deltas.js";
import { blankedNames, type ChildEnvOptions, childEnv } from "./env.js";
import { PENDING_APPLY_MAX_MS, SETTINGS_LATE_MS } from "./limits.js";
import { commandList, createMapState, forgetWindow, mapMessage } from "./map.js";
import { mcpMethods, SESSION_CLOSED } from "./mcp.js";
import { accessEvent } from "./planLimits.js";
import { createRequestBridge } from "./requests.js";
import {
  clampEffort,
  modelOverride,
  type ReadSettings,
  SETTINGS_READ_TIMEOUT_MS,
  type SettingsSnapshot,
  tierModel,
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
  mcpServerStatus?(): Promise<unknown>;
  reconnectMcpServer?(name: string): Promise<void>;
  toggleMcpServer?(name: string, enabled: boolean): Promise<void>;
  reloadPlugins?(options: {
    holdOnCacheImpact?: boolean;
    refuseIfBusy?: boolean;
  }): Promise<unknown>;
  rewindFiles?(userMessageId: string, options: { dryRun: boolean }): Promise<unknown>;
  stopTask?(taskId: string): Promise<void>;
  backgroundTasks?(toolUseId?: string): Promise<boolean>;
  accountInfo?(): Promise<unknown>;
  close(): void;
};

export type QueryFn = (args: { prompt: AsyncIterable<unknown>; options: object }) => SdkQuery;

const MIN_SETTINGS_ON_STDIN = [2, 1, 327];

export type VersionFn = (claudePath: string) => Promise<string | null>;

const VERSION_TIMEOUT_MS = 10_000;
// The owner's own settings; an account connection's id reaches the sidecar with its lane.
const OWN_CONNECTION = "inherit";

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

type OptionKind = "model" | "effort" | "mode";

type HeldPrompt = { message: unknown; uuid: string | undefined; text: string };

/** Rejects with "the agent did not answer" when `call` has not settled within `ms`. */
function timed(call: () => Promise<void>, ms: number): Promise<void> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("the agent did not answer")), ms);
    timer.unref?.();
    const settle =
      <T>(fn: (v: T) => void) =>
      (v: T) => {
        clearTimeout(timer);
        fn(v);
      };
    try {
      call().then(settle(resolve), settle(reject));
    } catch (err) {
      settle(reject)(err);
    }
  });
}

type Report = { level: string | null; model: string; at: number };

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

const lookup = (env: Record<string, unknown>, name: string, platform: string): unknown => {
  if (platform !== "win32") return env[name];
  // Names are case-insensitive on Windows; only the names are scanned, one value is read.
  const key = Object.keys(env).find((k) => k.toUpperCase() === name);
  return key === undefined ? undefined : env[key];
};

/**
 * One variable as the agent's start environment would hold it (see `childEnv`), read without
 * copying the environment: the host's extras win, and a profile drops a blanked name and the
 * agent's own variables unless its cloud kind keeps them.
 */
export function startEnvValue(
  name: string,
  { extra, profile, blanked, keep = [] }: ChildEnvOptions,
  source: NodeJS.ProcessEnv,
  platform: string,
): unknown {
  const fromExtra = extra ? lookup(extra, name, platform) : undefined;
  if (fromExtra !== undefined) return fromExtra;
  if (profile) {
    const kept = keep.some((k) => name.startsWith(k.toUpperCase()));
    const own = ["ANTHROPIC_", "CLAUDE_CODE_", "_CLAUDE_CODE_"].some((p) => name.startsWith(p));
    if (blanked.has(name) || (own && !kept)) return undefined;
  }
  return lookup(source, name, platform);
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

const sdkSessions: SessionFns = {
  getSessionMessages: async (id, o) => (await getSessionMessages(id, o)) as SessionEntry[],
  forkSession: (id, o) => forkSession(id, o),
};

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
  platform: string = process.platform,
  sessions: SessionFns = sdkSessions,
): AgentBackend {
  return {
    async start(start: StartParams, sink: (e: AgentEvent) => void): Promise<AgentSession> {
      const { claudePath } = start;
      if (claudePath === undefined) throw new Error("claudePath is required");
      const p = { ...start, claudePath };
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
        if (closed) throw new Error(SESSION_CLOSED);
      };

      const envOptions = {
        extra: p.configDir ? { ...p.env, CLAUDE_CONFIG_DIR: p.configDir } : p.env,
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
        enableFileCheckpointing: true,
        env: childEnv(envOptions, agentEnv(process.env)),
        ...(p.resumeId ? { resume: p.resumeId } : {}),
        ...(requested ? { permissionMode: requested } : {}),
        ...(p.settings ? { settings: p.settings, settingsDelivery: "initialize" } : {}),
      };
      const state = createMapState();
      let agentSessionId: string | null = null;
      let modeChecked = requested === undefined;
      const q = queryFn({ prompt: input.iterable, options });
      const rewind = typeof q.rewindFiles === "function" ? q.rewindFiles.bind(q) : undefined;
      const stop = typeof q.stopTask === "function" ? q.stopTask.bind(q) : undefined;
      const toBackground =
        typeof q.backgroundTasks === "function" ? q.backgroundTasks.bind(q) : undefined;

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
      // A level the user chose stays wanted across model changes; the agent's report for the
      // model it ran wins until the user chooses again. Peroun never sends a level unasked.
      let clock = 0;
      let picked: { level: string; at: number } | undefined;
      // The agent's word on effort holds for the model it was given for: the init frame's, and
      // the level its applied settings report (already lowered to what that model supports).
      let reported: Report | undefined;
      let appliedEffort: Report | undefined;
      // The model shown when the agent's settings were asked for, kept until it answers.
      let askedModel: string | undefined;
      let settingsPending = false;
      let settingsAskedMs = 0;
      let agentModel: string | null | undefined;
      let snapshot: SettingsSnapshot = UNKNOWN_SETTINGS;
      const settings = isDict(p.settings) ? p.settings : {};
      const profileEnv = isDict(settings.env) ? settings.env : {};
      // Only this one variable is read from the agent's start environment.
      const startModel = tierModel(
        startEnvValue("ANTHROPIC_MODEL", envOptions, processEnv, platform),
      );
      // ANTHROPIC_MODEL outranks the `model` setting. Its tiers, highest first: managed policy,
      // the profile (the agent's flag settings), the settings files, the start environment.
      const overrideModel = (): string | null | undefined => {
        const tiers = [
          snapshot.managedEnvModel,
          "ANTHROPIC_MODEL" in profileEnv ? tierModel(profileEnv.ANTHROPIC_MODEL) : undefined,
          snapshot.envModel,
          startModel,
        ];
        const decided = tiers.find((t) => t !== undefined);
        return decided === "" ? undefined : decided;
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
      const guessedEffort = (): string | null =>
        (isEffortLevel(settings.effortLevel) ? settings.effortLevel : null) ?? snapshot.effort;
      const resolveEffort = (list: ModelOption[], model: string | null): string | null => {
        const row = list.find((r) => r.value === model);
        // A model that offers no levels takes none.
        if (row && row.effortLevels.length === 0) return null;
        const fresh = [reported, appliedEffort]
          .filter((r): r is Report => r !== undefined)
          .filter(
            (r) => (!picked || r.at > picked.at) && currentModel(r.model, list, model) === model,
          )
          .sort((a, b) => b.at - a.at)[0];
        if (fresh) return clampEffort(fresh.level, row?.effortLevels ?? []);
        // The expected level: what was wanted, as this model can run it.
        const wanted =
          picked?.level ?? guessedEffort() ?? reported?.level ?? appliedEffort?.level ?? null;
        return clampEffort(wanted, row?.effortLevels ?? []);
      };
      // Picks sent to the agent and not yet answered: the list shows them, marked pending.
      const outbox: [OptionKind, string][] = [];
      let inFlight: [OptionKind, string] | null = null;
      const flight = (): Partial<Record<OptionKind, string>> => {
        const out: Partial<Record<OptionKind, string>> = {};
        for (const [k, v] of inFlight ? [inFlight, ...outbox] : outbox) out[k] = v;
        return out;
      };
      const emitModels = () => {
        if (!rows || closed) return;
        const models = rows.map((r) => ({ ...r }));
        const due = flight();
        const shown = due.model !== undefined ? currentModel(due.model, rows, current) : current;
        const row = rows.find((r) => r.value === shown);
        // A pending model shows the level it would run, as the list does once it applies.
        const level =
          due.effort !== undefined
            ? clampEffort(due.effort, row?.effortLevels ?? [])
            : due.model !== undefined
              ? resolveEffort(rows, shown)
              : effort;
        emit({ kind: "models", models, current: shown, effort: level });
        if (due.model !== undefined || due.effort !== undefined) {
          emit({ kind: "optionsQueued", ...due });
        }
      };
      const updateModels = (always = false) => {
        if (!rows) return;
        const next = resolveCurrent(rows);
        const level = resolveEffort(rows, next);
        if (!always && next === current && level === effort) return;
        current = next;
        effort = level;
        emitModels();
      };
      // Until the agent answers (its model list or an init frame), picks are kept here and a
      // message sent behind them is held, so the first turn runs with what the owner chose.
      let waiting = typeof q.supportedModels === "function";
      let answered = false;
      let modePicked = false;
      let pending: Partial<Record<OptionKind, string>> = {};
      let held: HeldPrompt[] = [];
      let sending = false;
      let modeFailure: string | null = null;
      // The mode the settings files name, once read.
      let filesMode: string | null = null;
      const calls: Record<OptionKind, (value: string) => Promise<void>> = {
        model: (model) => (q.setModel as (m: string) => Promise<void>)(model),
        effort: (level) =>
          (q.applyFlagSettings as (s: { effortLevel: string }) => Promise<void>)({
            effortLevel: level,
          }),
        mode: (mode) => q.setPermissionMode(mode as PermissionMode),
      };
      const effects: Record<OptionKind, (value: string) => void> = {
        model: (model) => {
          const asking = settingsPending && Date.now() - settingsAskedMs <= SETTINGS_LATE_MS;
          if (asking && askedModel === undefined && current) askedModel = current;
          for (const e of forgetWindow(state)) emit(e);
          reportedModel = model || null;
          updateModels(true);
        },
        effort: (level) => {
          picked = { level, at: ++clock };
          updateModels(true);
        },
        mode: (mode) => {
          state.mode = mode;
          emit({ kind: "modeChanged", mode });
        },
      };
      const returnHeld = (): boolean => {
        const prompts = held.map(({ uuid, text }) =>
          uuid === undefined ? { text } : { uuid, text },
        );
        held = [];
        if (prompts.length > 0) emit({ kind: "promptsReturned", prompts });
        return prompts.length > 0;
      };
      const settleHeld = () => {
        const failure = modeFailure;
        modeFailure = null;
        if (failure === null) {
          for (const h of held.splice(0)) input.push(h.message);
          return;
        }
        const returned = returnHeld();
        const tail = returned ? "; your message was not sent" : "";
        emit({ kind: "notice", text: `Could not set the mode: ${failure}${tail}` });
        modePicked = false;
        const known = state.mode ?? requested ?? filesMode;
        if (known) {
          settingsModeSent = true;
          emit({ kind: "modeChanged", mode: known });
        } else emit({ kind: "optionsQueued" });
      };
      const sendOne = async (kind: OptionKind, value: string): Promise<string | null> => {
        try {
          await timed(() => calls[kind](value), PENDING_APPLY_MAX_MS);
          inFlight = null;
          if (!closed) effects[kind](value);
          return null;
        } catch (err) {
          inFlight = null;
          return err instanceof Error ? err.message : String(err);
        }
      };
      const pump = async () => {
        if (sending) return;
        sending = true;
        for (let next = outbox.shift(); next && !closed; next = outbox.shift()) {
          const [kind, value] = next;
          inFlight = next;
          const reason = await sendOne(kind, value);
          if (closed) continue;
          if (kind === "mode") modeFailure = reason;
          else if (reason !== null) {
            emit({ kind: "notice", text: `Could not set the ${kind}: ${reason}` });
            updateModels(true);
          }
        }
        sending = false;
        if (!closed) settleHeld();
      };
      const send = (kind: OptionKind, value: string) => {
        const at = outbox.findIndex(([k]) => k === kind);
        if (at >= 0) outbox[at] = [kind, value];
        else outbox.push([kind, value]);
        void pump();
      };
      const endWaiting = () => {
        if (!waiting || closed) return;
        waiting = false;
        const order: OptionKind[] = ["model", "effort", "mode"];
        const picks = pending;
        pending = {};
        for (const kind of order) {
          const value = picks[kind];
          if (value !== undefined) outbox.push([kind, value]);
        }
        if (outbox.length > 0) void pump();
        else settleHeld();
      };
      const pick = async (kind: OptionKind, value: string): Promise<{ queued: boolean }> => {
        if (waiting) {
          pending[kind] = value;
          emit({ kind: "optionsQueued", ...pending });
          return { queued: true };
        }
        // Without the agent's answer the library holds the call until the agent can take it.
        if (!answered || sending) {
          send(kind, value);
          return { queued: false };
        }
        await calls[kind](value);
        effects[kind](value);
        return { queued: false };
      };
      // Asked when the session opens, so a model can be chosen for the first prompt. The SDK
      // answers from the agent's initialize reply, which it receives anyway; the model is not
      // called.
      const announceModels = async () => {
        if (typeof q.supportedModels !== "function") return;
        try {
          rows = modelRows(await q.supportedModels());
          answered = true;
        } catch {
          rows = null;
        }
        endWaiting();
        updateModels(true);
      };
      void announceModels();
      let accessAsked = false;
      const askAccess = () => {
        if (accessAsked || typeof q.accountInfo !== "function") return;
        accessAsked = true;
        const ask = q.accountInfo.bind(q);
        const named = (start as { profileKind?: unknown }).profileKind;
        const profileKind = typeof named === "string" ? named : null;
        Promise.resolve()
          .then(ask)
          .then((info) => {
            if (closed || info == null) return;
            const event = accessEvent(info, profileKind);
            if (event) emit(event);
          })
          .catch(() => {});
      };
      // Init frames carry the session's current model and effort; the newest one wins.
      const onReady = (model: string, m: unknown) => {
        askAccess();
        reportedModel = model || null;
        if (isDict(m) && "effort" in m) {
          const level = isEffortLevel(m.effort) ? m.effort : null;
          reported = { level, model, at: ++clock };
        }
        updateModels();
      };

      // The init frame comes only with the first turn; until then the pills show what the
      // settings files and the agent's applied settings say. Neither read calls the model.
      let readyArrived = false;
      let settingsModeSent = false;
      const announceSettingsMode = (mode: string | null) => {
        if (!mode || settingsModeSent || requested || closed || readyArrived || modePicked) return;
        settingsModeSent = true;
        emit({ kind: "settingsMode", mode });
      };
      const fromProfile = profileMode(p.settings);
      filesMode = fromProfile;
      if (fromProfile) queueMicrotask(() => announceSettingsMode(fromProfile));
      void within(() => readSettings(p.cwd), SETTINGS_READ_TIMEOUT_MS, UNKNOWN_SETTINGS).then(
        (read) => {
          if (closed) return;
          snapshot = read;
          filesMode = fromProfile ?? read.mode;
          if (!fromProfile) announceSettingsMode(read.mode);
          updateModels();
        },
      );
      if (typeof q.getSettings === "function") {
        const getSettings = q.getSettings.bind(q);
        // The answer describes the session as it was when asked: it ranks below anything newer
        // (an init frame's effort, a pick) and belongs to the model of that moment.
        const askedAt = ++clock;
        settingsAskedMs = Date.now();
        askedModel = current ?? undefined;
        settingsPending = true;
        // The display does not wait for it; an answer up to SETTINGS_LATE_MS after the ask counts.
        void new Promise<unknown>((resolve) => {
          try {
            getSettings().then(resolve, () => resolve(null));
          } catch {
            resolve(null);
          }
        }).then((answer) => {
          settingsPending = false;
          if (closed || Date.now() - settingsAskedMs > SETTINGS_LATE_MS) return;
          const agent = applied(answer);
          agentModel = modelOverride(agent.model);
          const model = agentModel ?? askedModel ?? reportedModel ?? current;
          if (isEffortLevel(agent.effort) && model) {
            appliedEffort = { level: agent.effort, model, at: askedAt };
          }
          updateModels();
        });
      }

      const signalAccount = (event: unknown) => {
        const account = accountSignal(event, p.connection ?? OWN_CONNECTION);
        if (account !== null) emit({ kind: "authRequired", methods: [], account });
      };
      void (async () => {
        try {
          for await (const m of q) {
            if (closed) break;
            for (const e of mapMessage(m, state)) {
              if (e.kind === "error") signalAccount(e);
              // A pushed list is newer than any answer still on its way.
              if (e.kind === "commands") commandsAsked++;
              if (e.kind === "ready") readyArrived = true;
              emit(e);
              if (e.kind !== "ready") continue;
              agentSessionId = e.agentSessionId || agentSessionId;
              answered = true;
              endWaiting();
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
          signalAccount(err);
          emit({ kind: "error", message });
          emitClosed(message);
        }
      })();

      return {
        async prompt(text, extra) {
          assertOpen();
          const message = {
            type: "user",
            message: { role: "user", content: userContent(text, extra?.images ?? []) },
            parent_tool_use_id: null,
            origin: { kind: "human" },
            ...(extra?.uuid === undefined ? {} : { uuid: extra.uuid }),
          };
          const behind = (waiting && Object.keys(pending).length > 0) || sending || held.length > 0;
          if (behind) held.push({ message, text, uuid: extra?.uuid });
          else input.push(message);
        },
        async interrupt() {
          assertOpen();
          bridge.cancelAll();
          returnHeld();
          await q.interrupt();
        },
        async setMode(mode) {
          const allowed = checkMode(mode);
          assertOpen();
          modeChecked = true;
          modePicked = true;
          return pick("mode", allowed);
        },
        async setModel(model) {
          assertOpen();
          if (typeof q.setModel !== "function") throw new Error("The agent cannot change models");
          return pick("model", model);
        },
        async setEffort(level) {
          if (!isEffortLevel(level)) throw new Error(`Effort level not allowed: ${String(level)}`);
          assertOpen();
          if (typeof q.applyFlagSettings !== "function") {
            throw new Error("The agent cannot change the effort level");
          }
          return pick("effort", level);
        },
        ...mcpMethods(q, assertOpen),
        ...(rewind
          ? {
              rewindFiles: async (uuid: string, dryRun: boolean) => {
                assertOpen();
                return toRewindResult(await rewind(uuid, { dryRun }), dryRun);
              },
            }
          : {}),
        ...(stop
          ? {
              stopTask: async (taskId: string) => {
                assertOpen();
                await stop(taskId);
              },
            }
          : {}),
        ...(toBackground
          ? {
              backgroundTasks: async (toolUseId: string) => {
                assertOpen();
                return (await toBackground(toolUseId)) === true;
              },
            }
          : {}),
        fork: async (uuid) => ({
          agentSessionId: await forkBefore(sessions, agentSessionId, p.cwd, uuid),
        }),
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
