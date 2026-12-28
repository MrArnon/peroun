//! The limits of the spec's Limits table that are neither the host's, the sidecar's nor the UI's,
//! and the named lists of code keys and guard keys.

pub const MAX_SETTINGS_BYTES: usize = 1_048_576;
pub const MAX_JSON_DEPTH: usize = 64;
pub const MAX_FRONT_MATTER_BYTES: usize = 65_536;
pub const MAX_FRONT_MATTER_FIELDS: usize = 50;
pub const MAX_DESCRIPTION_CHARS: usize = 500;
pub const MAX_ITEMS_PER_KIND: usize = 1_000;
pub const MAX_SCAN_ENTRIES: usize = 20_000;
pub const MAX_LIST_DEPTH: usize = 8;
pub const MAX_NEW_DEPTH: usize = 3;
pub const MAX_MEMORY_FILES: usize = 200;
pub const NAME_PATTERN: &str = "^[a-z0-9][a-z0-9-]{0,63}$";
pub const MAX_RULES: usize = 1_000;
pub const MAX_RULE_CHARS: usize = 1_024;
pub const MAX_EXTRA_DIRS: usize = 100;
pub const MAX_PATH_CHARS: usize = 4_096;
pub const MAX_ENV_VARS: usize = 500;
pub const ENV_NAME_PATTERN: &str = "^[A-Za-z_][A-Za-z0-9_]{0,255}$";
pub const MAX_ENV_VALUE_CHARS: usize = 32_768;
pub const MODEL_PATTERN: &str = r"^[A-Za-z0-9._:/@\[\]-]{1,200}$";
pub const MAX_STYLE_NAME_CHARS: usize = 100;
pub const MAX_COMMAND_CHARS: usize = 8_192;
pub const MAX_PADDING: u32 = 20;
pub const MAX_HOOK_GROUPS: usize = 100;
pub const MAX_HOOKS_PER_GROUP: usize = 50;
pub const MAX_MATCHER_CHARS: usize = 1_024;
pub const MAX_HOOK_TIMEOUT_S: u32 = 3_600;
pub const MAX_SAMPLE_BYTES: usize = 65_536;
pub const MAX_EDITS: usize = 200;

/// Settings keys whose value is a command the agent runs; `*` stands for any one key.
pub const COMMAND_KEYS: [&str; 18] = [
    "hooks.*.command",
    "hooks.*.args",
    "hooks.*.url",
    "hooks.*.server",
    "hooks.*.tool",
    "statusLine.command",
    "subagentStatusLine.command",
    "fileSuggestion.command",
    "apiKeyHelper",
    "awsAuthRefresh",
    "awsCredentialExport",
    "gcpAuthRefresh",
    "otelHeadersHelper",
    "customHeadersHelper",
    "proxyAuthHelper",
    "processWrapper",
    "policyHelper",
    "sshHostCommands",
];

/// Environment names that change what loads or which shell runs, compared in any case.
pub const LOADER_ENV: [&str; 19] = [
    "NODE_OPTIONS",
    "NODE_PATH",
    "BASH_ENV",
    "ENV",
    "ZDOTDIR",
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "DYLD_INSERT_LIBRARIES",
    "DYLD_LIBRARY_PATH",
    "PATH",
    "SHELL",
    "CLAUDE_CODE_SHELL",
    "CLAUDE_CODE_SHELL_PREFIX",
    "CLAUDE_CODE_PROCESS_WRAPPER",
    "CLAUDE_CODE_GIT_BASH_PATH",
    "CLAUDE_CODE_USE_POWERSHELL_TOOL",
    "CLAUDE_ENV_FILE",
    "USE_BUILTIN_RIPGREP",
    "CLAUDE_CODE_MANAGED_SETTINGS_PATH",
];

pub const SERVER_KEYS: [&str; 7] = [
    "enabledPlugins",
    "enableAllProjectMcpServers",
    "enabledMcpjsonServers",
    "extraKnownMarketplaces",
    "additionalMarketplaces",
    "prependPlugins",
    "appendPlugins",
];

/// Keys that set a permission mode or skip a prompt; any value not on [`ASKING_MODES`] is code.
pub const MODE_KEYS: [&str; 5] = [
    "permissions.defaultMode",
    "skipDangerousModePermissionPrompt",
    "skipAutoPermissionPrompt",
    "useAutoModeDuringPlan",
    "permissions.webFetchAllowRulesSkipAsk",
];

pub const BYPASS_MODE: &str = "bypassPermissions";

/// The modes that ask at least as often as the default, strictest first.
pub const ASKING_MODES: [&str; 2] = ["plan", "default"];

pub const GUARD_KEYS: [&str; 12] = [
    "disableAllHooks",
    "permissions.deny",
    "permissions.ask",
    "permissions.disableBypassPermissionsMode",
    "permissions.disableAutoMode",
    "disableAutoMode",
    "permissions.denyInsteadOfPrompting",
    "permissions.blockReadsOutsideWorkingDirectories",
    "permissions.blockWritesOutsideWorkingDirectories",
    "disableSkillShellExecution",
    "sandbox.enabled",
    "allowManagedHooksOnly",
];

/// Front matter fields of agents, commands and skills that run code or skip prompts.
pub const CODE_FIELDS: [&str; 4] = ["hooks", "allowed-tools", "permissionMode", "mcpServers"];

/// Starts a command's or skill's shell line, `` !`…` ``.
pub const SHELL_LINE_PREFIX: &str = "!";

pub const MAX_PLUGINS: usize = 100;
pub const MAX_SKILL_FILES: usize = 200;
pub const MAX_SKILL_DEPTH: usize = 4;
pub const MAX_IMPORT_DEPTH: usize = 4;
pub const MAX_IMPORTS: usize = 100;
pub const MAX_OTHER_FILES: usize = 50;
pub const MAX_OTHER_FILE_BYTES: usize = 1_048_576;
pub const MAX_WATCHED_FILES: usize = 5_000;

/// Other agents' files never listed, as they hold sign-in data; compared in any case.
pub const SECRET_ONLY_FILES: [&str; 18] = [
    "auth.json",
    ".env",
    "oauth_creds.json",
    "google_accounts.json",
    "gemini-credentials.json",
    "mcp-oauth-tokens.json",
    "subscription_credentials.json",
    "installation_id",
    "config.json",
    "providers.json",
    "mcp-oauth-config",
    "mcp-secrets",
    "oidc_tokens.json",
    "oidc_tokens.sealed.json",
    "mcp_oauth_tokens.json",
    "auth_mechanism.json",
    "credentials",
    "device_id",
];

/// Environment keys a settings file may hold that can move into a connection profile's key.
pub const MOVABLE_KEYS: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];
