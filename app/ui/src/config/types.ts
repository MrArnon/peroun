import type { ConfigTarget, ItemKind } from "../api";

export type {
  Backup,
  ConfigItem,
  ConfigOverview,
  ConfigSaved,
  ConfigTarget,
  HookInput,
  HookRow,
  HookRun,
  ItemKind,
  Level,
  LevelInfo,
  Masked,
  Preview,
  Problem,
  Reach,
  SettingRow,
  SettingsEdit,
  SettingsView,
} from "../api";

export type FormKind = "permissions" | "environment" | "model" | "statusLine" | "outputStyle";
export type FormRequest =
  | { kind: FormKind; target: ConfigTarget }
  | { kind: "new"; target: ConfigTarget; itemKind: ItemKind }
  | { kind: "delete" | "backups"; itemId: string };
// allHooks off: set disableAllHooks at target; on: remove it at target (one level per request)
export type HookRequest =
  | { kind: "add"; target: ConfigTarget; event: string | null }
  | { kind: "edit" | "run" | "remove"; hookId: string }
  | { kind: "switch"; hookId: string; on: boolean }
  | { kind: "allHooks"; target: ConfigTarget; off: boolean };
