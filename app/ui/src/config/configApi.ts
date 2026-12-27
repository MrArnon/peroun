import { invoke } from "@tauri-apps/api/core";
import type {
  Backup,
  ConfigOverview,
  ConfigSaved,
  ConfigTarget,
  HookInput,
  HookRun,
  ItemKind,
  Level,
  Preview,
  SettingsEdit,
} from "./types";

export const configOverview = (folder: string | null) =>
  invoke<ConfigOverview>("config_overview", { folder });
export const configStamps = (folder: string | null) => invoke<string>("config_stamps", { folder });
export const configPreview = (
  target: ConfigTarget,
  edits: SettingsEdit[],
  baseHash: string | null,
) => invoke<Preview>("config_preview", { target, edits, baseHash });
export const configSave = (previewId: string) => invoke<ConfigSaved>("config_save", { previewId });
// answers the canonical path, now granted to the viewer
export const configOpen = (itemId: string) => invoke<string>("config_open", { itemId });
export const configCheck = (id: string, text: string, lineEnds: "lf" | "crlf") =>
  invoke<Preview>("config_check", { id, text, lineEnds });
export const configNew = (level: Level, folder: string | null, kind: ItemKind, name: string) =>
  invoke<Preview>("config_new", { level, folder, kind, name });
export const configDelete = (itemId: string) => invoke<Preview>("config_delete", { itemId });
export const configBackups = (itemId: string) => invoke<Backup[]>("config_backups", { itemId });
export const configRestore = (itemId: string, backupId: string) =>
  invoke<Preview>("config_restore", { itemId, backupId });
export const configForgetBackups = (itemId: string) =>
  invoke<void>("config_forget_backups", { itemId });
export const configPickFolder = () => invoke<string | null>("config_pick_folder");
export const configHookEdit = (target: ConfigTarget, hook: HookInput, hookId: string | null) =>
  invoke<Preview>("config_hook_edit", { target, hook, hookId });
export const configHookRemove = (hookId: string) =>
  invoke<Preview>("config_hook_remove", { hookId });
export const configHookSetOn = (hookId: string, on: boolean) =>
  invoke<Preview>("config_hook_set_on", { hookId, on });
export const configHookSample = (hookId: string) =>
  invoke<string>("config_hook_sample", { hookId });
// null: the owner cancelled the confirmation
export const configHookRun = (hookId: string, sample: string) =>
  invoke<HookRun | null>("config_hook_run", { hookId, sample });
