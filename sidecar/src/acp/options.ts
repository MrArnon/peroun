import type { AgentEvent, ModelOption } from "../protocol.js";
import { RpcError } from "./connection.js";
import { decodeModeId, isObject } from "./decode.js";
import { clean, cut } from "./limits.js";
import {
  type AgentMode,
  type ConfigOption,
  type ConfigValue,
  MAX_MODE_DESCRIPTION_CHARS,
  MAX_MODE_ID_CHARS,
  MAX_MODE_NAME_CHARS,
  MAX_MODES,
  MAX_OPTION_DESCRIPTION_CHARS,
  MAX_OPTION_ID_CHARS,
  MAX_OPTION_NAME_CHARS,
  MAX_OPTION_VALUE_CHARS,
  MAX_OPTION_VALUES,
  MAX_OPTIONS,
  TEXT,
} from "./types.js";

const INVALID_PARAMS = -32602;
const METHOD_NOT_FOUND = -32601;

type Select = Extract<ConfigOption, { type: "select" }>;

const text = (v: unknown, max: number): string | null => {
  if (typeof v !== "string") return null;
  const out = clean(cut(v, max));
  return out === "" ? null : out;
};

/** An id sent back to the agent: whole or left out, never cut or cleaned. */
const exactId = (v: unknown, max: number): string | null => {
  if (typeof v !== "string" || v === "" || clean(v) !== v) return null;
  return cut(v, max) === v ? v : null;
};

function decodeModes(v: unknown): AgentMode[] {
  if (!Array.isArray(v)) return [];
  const out: AgentMode[] = [];
  const seen = new Set<string>();
  for (const m of v) {
    if (out.length >= MAX_MODES) break;
    const id = isObject(m) ? exactId(m.id, MAX_MODE_ID_CHARS) : null;
    if (!isObject(m) || id === null || seen.has(id)) continue;
    seen.add(id);
    out.push({
      id,
      name: text(m.name, MAX_MODE_NAME_CHARS) ?? id,
      description: text(m.description, MAX_MODE_DESCRIPTION_CHARS),
    });
  }
  return out;
}

/** A select's values, groups flattened in order. */
function decodeValues(v: unknown): ConfigValue[] {
  const out: ConfigValue[] = [];
  const seen = new Set<string>();
  const visit = (items: unknown, nested: boolean) => {
    if (!Array.isArray(items)) return;
    for (const item of items) {
      if (out.length >= MAX_OPTION_VALUES) return;
      if (!isObject(item)) continue;
      if (!nested && Array.isArray(item.options)) {
        visit(item.options, true);
        continue;
      }
      const value = exactId(item.value, MAX_OPTION_VALUE_CHARS);
      if (value === null || seen.has(value)) continue;
      seen.add(value);
      out.push({
        value,
        name: text(item.name, MAX_OPTION_NAME_CHARS) ?? value,
        description: text(item.description, MAX_OPTION_DESCRIPTION_CHARS),
      });
    }
  };
  visit(v, false);
  return out;
}

function decodeOption(o: Record<string, unknown>, id: string): ConfigOption | null {
  const base = {
    id,
    name: text(o.name, MAX_OPTION_NAME_CHARS) ?? id,
    description: text(o.description, MAX_OPTION_DESCRIPTION_CHARS),
    category: text(o.category, MAX_OPTION_ID_CHARS),
  };
  if (o.type === "boolean") return { type: "boolean", ...base, current: o.currentValue === true };
  if (o.type !== "select" || typeof o.currentValue !== "string") return null;
  const current = clean(cut(o.currentValue, MAX_OPTION_VALUE_CHARS));
  return { type: "select", ...base, current, values: decodeValues(o.options) };
}

/** `configOptions`; `null` when it is not a list. */
export function decodeConfigOptions(v: unknown): ConfigOption[] | null {
  if (!Array.isArray(v)) return null;
  const out: ConfigOption[] = [];
  const seen = new Set<string>();
  for (const o of v) {
    if (out.length >= MAX_OPTIONS) break;
    const id = isObject(o) ? exactId(o.id, MAX_OPTION_ID_CHARS) : null;
    if (!isObject(o) || id === null || seen.has(id)) continue;
    const option = decodeOption(o, id);
    if (option === null) continue;
    seen.add(id);
    out.push(option);
  }
  return out;
}

type FieldModels = { models: ModelOption[]; current: string | null };

/** The unstable `models` field. */
function decodeFieldModels(v: Record<string, unknown>): FieldModels {
  const models: ModelOption[] = [];
  const seen = new Set<string>();
  for (const m of Array.isArray(v.availableModels) ? v.availableModels : []) {
    if (models.length >= MAX_OPTION_VALUES) break;
    const value = isObject(m) ? exactId(m.modelId, MAX_OPTION_VALUE_CHARS) : null;
    if (!isObject(m) || value === null || seen.has(value)) continue;
    seen.add(value);
    models.push({
      value,
      displayName: text(m.name, MAX_OPTION_NAME_CHARS) ?? value,
      description: text(m.description, MAX_OPTION_DESCRIPTION_CHARS) ?? "",
      effortLevels: [],
    });
  }
  return { models, current: text(v.currentModelId, MAX_OPTION_VALUE_CHARS) };
}

const firstSelect = (options: ConfigOption[], category: string): Select | undefined =>
  options.find((o): o is Select => o.type === "select" && o.category === category);

const noSuch = (line: string) => new RpcError(INVALID_PARAMS, line);

export type Settings = {
  /** Takes the session's answer; returns what `ready` carries. */
  fromAnswer(result: Record<string, unknown>): { model: string; mode: string | null };
  hasModes(): boolean;
  /** The answer's state, sent once after `ready`. */
  emitAll(): void;
  /** `config_option_update`'s list. */
  update(raw: unknown): void;
  /** `current_mode_update`'s id; the mapper has sent `modeChanged`. */
  modeUpdate(raw: unknown): void;
  setAgentMode(modeId: string): Promise<void>;
  setConfig(configId: string, value: string | boolean): Promise<void>;
  setModel(model: string): Promise<void>;
};

/** The agent's modes, models and options; `send` adds the session id and the time limit. */
export function createSettings(
  push: (e: AgentEvent) => void,
  send: (method: string, params: object) => Promise<unknown>,
): Settings {
  let live = false;
  let listed: AgentMode[] | null = null;
  let current: string | null = null;
  let options: ConfigOption[] = [];
  let field: FieldModels | null = null;

  const modeOption = () => (listed === null ? firstSelect(options, "mode") : undefined);
  const modelOption = () => firstSelect(options, "model");

  const pushModes = () => {
    if (listed !== null) {
      push({ kind: "agentModes", current, modes: listed, configId: null });
      return;
    }
    const o = modeOption();
    if (!o) return;
    const modes = o.values.map((v) => ({ id: v.value, name: v.name, description: v.description }));
    push({ kind: "agentModes", current: o.current, modes, configId: o.id });
  };
  const pushModels = () => {
    const o = modelOption();
    if (o) {
      const models = o.values.map((v) => ({
        value: v.value,
        displayName: v.name,
        description: v.description ?? "",
        effortLevels: [],
      }));
      push({ kind: "models", models, current: o.current, effort: null });
    } else if (field) push({ kind: "models", ...field, effort: null });
  };
  const pushOptions = () => {
    push({ kind: "configOptions", options });
    if (modelOption()) pushModels();
    if (modeOption()) pushModes();
  };

  const apply = (raw: unknown) => {
    const decoded = decodeConfigOptions(raw);
    if (decoded === null) return false;
    options = decoded;
    if (live) pushOptions();
    return true;
  };

  const setConfig = async (configId: string, value: string | boolean) => {
    const o = options.find((x) => x.id === configId);
    let params: object | null = null;
    if (
      o?.type === "select" &&
      typeof value === "string" &&
      o.values.some((v) => v.value === value)
    )
      params = { configId, value };
    else if (o?.type === "boolean" && typeof value === "boolean")
      params = { configId, type: "boolean", value };
    if (params === null) throw noSuch(TEXT.noSuchOption);
    const answer = await send("session/set_config_option", params);
    if (apply(isObject(answer) ? answer.configOptions : undefined)) return;
    options = options.map((x) =>
      x.id === configId ? ({ ...x, current: value } as ConfigOption) : x,
    );
    pushOptions();
  };

  return {
    fromAnswer(result) {
      apply(result.configOptions);
      if (isObject(result.modes) && Array.isArray(result.modes.availableModes)) {
        listed = decodeModes(result.modes.availableModes);
        current = decodeModeId(result.modes.currentModeId);
      }
      if (isObject(result.models)) field = decodeFieldModels(result.models);
      const mo = modelOption();
      const model = mo
        ? mo.values.find((v) => v.value === mo.current)?.name
        : field?.models.find((m) => m.value === field?.current)?.displayName;
      return {
        model: model ?? "",
        mode: listed !== null ? current : (modeOption()?.current ?? null),
      };
    },
    hasModes: () => listed !== null || modeOption() !== undefined,
    emitAll() {
      live = true;
      pushModes();
      if (options.length > 0) push({ kind: "configOptions", options });
      pushModels();
    },
    update(raw) {
      apply(raw);
    },
    modeUpdate(raw) {
      const id = decodeModeId(raw);
      if (id === null || listed === null) return;
      current = id;
      if (live) pushModes();
    },
    async setAgentMode(modeId) {
      if (listed !== null) {
        if (!listed.some((m) => m.id === modeId)) throw noSuch(TEXT.noSuchMode);
        await send("session/set_mode", { modeId });
        current = modeId;
        pushModes();
        return;
      }
      const o = modeOption();
      if (!o?.values.some((v) => v.value === modeId)) throw noSuch(TEXT.noSuchMode);
      await setConfig(o.id, modeId);
      push({ kind: "modeChanged", mode: modeOption()?.current ?? modeId });
    },
    setConfig,
    async setModel(model) {
      const o = modelOption();
      if (o) return setConfig(o.id, model);
      if (!field) throw new RpcError(METHOD_NOT_FOUND, "Method not found");
      if (!field.models.some((m) => m.value === model)) throw noSuch(TEXT.noSuchOption);
      await send("session/set_model", { modelId: model });
      field = { ...field, current: model };
      pushModels();
    },
  };
}
