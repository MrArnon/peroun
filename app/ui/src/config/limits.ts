// The limits the forms check, mirrored from the core, and the lines the view shows itself.

export const MAX_RULES = 1_000;
export const MAX_RULE_CHARS = 1_024;
export const MAX_EXTRA_DIRS = 100;
export const MAX_PATH_CHARS = 4_096;
export const MAX_ENV_VARS = 500;
export const ENV_NAME_PATTERN = /^[A-Za-z_][A-Za-z0-9_]{0,255}$/;
export const MAX_ENV_VALUE_CHARS = 32_768;
export const NAME_PATTERN = /^[a-z0-9][a-z0-9-]{0,63}$/;
export const MODEL_PATTERN = /^[A-Za-z0-9._:/@[\]-]{1,200}$/;
export const MAX_STYLE_NAME_CHARS = 100;
export const MAX_COMMAND_CHARS = 8_192;
export const MAX_PADDING = 20;
export const MAX_HOOK_GROUPS = 100;
export const MAX_HOOKS_PER_GROUP = 50;
export const MAX_MATCHER_CHARS = 1_024;
export const MAX_HOOK_TIMEOUT_S = 3_600;
export const MAX_SAMPLE_BYTES = 65_536;
export const MAX_PROFILE_NAME_CHARS = 64;

export const STAMP_POLL_MS = 5_000;
export const MASK = "\u2022\u2022\u2022";

export const NO_BYPASS_LINE =
  "Peroun does not set the mode that skips every permission prompt; change it outside Peroun if you mean to";
export const NOT_SANDBOX_LINE = "This is not a sandbox: the command can read and change your files";

export const BUILT_IN_STYLES = ["default", "Explanatory", "Learning", "Proactive"] as const;

const TOOLS = ["Bash", "Edit", "Write", "Read", "Glob", "Grep", "WebFetch", "Agent"];

/** The hook events in the agent's order, each with the matchers to suggest. */
export const HOOK_EVENTS: readonly { event: string; matchers: readonly string[] }[] = [
  { event: "PreToolUse", matchers: TOOLS },
  { event: "PostToolUse", matchers: TOOLS },
  { event: "PostToolUseFailure", matchers: TOOLS },
  { event: "PostToolBatch", matchers: [] },
  { event: "Notification", matchers: [] },
  { event: "UserPromptSubmit", matchers: [] },
  { event: "UserPromptExpansion", matchers: [] },
  { event: "SessionStart", matchers: ["startup", "resume", "clear", "compact"] },
  { event: "SessionEnd", matchers: [] },
  { event: "Stop", matchers: [] },
  { event: "StopFailure", matchers: [] },
  { event: "Interrupt", matchers: [] },
  { event: "SubagentStart", matchers: ["general-purpose"] },
  { event: "SubagentStop", matchers: ["general-purpose"] },
  { event: "PreCompact", matchers: ["manual", "auto"] },
  { event: "PostCompact", matchers: ["manual", "auto"] },
  { event: "PreModelSwitch", matchers: [] },
  { event: "PostModelSwitch", matchers: [] },
  { event: "PermissionRequest", matchers: TOOLS },
  { event: "PermissionDenied", matchers: [] },
  { event: "Setup", matchers: [] },
  { event: "TeammateIdle", matchers: [] },
  { event: "TaskCreated", matchers: [] },
  { event: "TaskCompleted", matchers: [] },
  { event: "Elicitation", matchers: [] },
  { event: "ElicitationResult", matchers: [] },
  { event: "ConfigChange", matchers: [] },
  { event: "WorktreeCreate", matchers: [] },
  { event: "WorktreeRemove", matchers: [] },
  { event: "InstructionsLoaded", matchers: [] },
  { event: "CwdChanged", matchers: [] },
  { event: "FileChanged", matchers: [] },
  { event: "DirectoryAdded", matchers: [] },
  { event: "MessageDisplay", matchers: [] },
  { event: "PreSkillShellCommand", matchers: [] },
];
