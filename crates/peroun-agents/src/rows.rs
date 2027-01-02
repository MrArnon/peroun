use peroun_paths::Os;

use crate::table::{AccountSpec, AgentRow, Answer, FixedConfig, SignOut, StatusProbe};

const PROPRIETARY: &str = "Proprietary (its makers' licence and terms)";

static CODEX: AccountSpec = AccountSpec {
    program: Some("codex"),
    home_var: "CODEX_HOME",
    sign_in: &["login", "--device-auth"],
    status: StatusProbe {
        args: &["login", "status"],
        signed_in: Answer {
            exit: 0,
            line: None,
        },
        signed_out: Answer {
            exit: 1,
            line: Some("Not logged in"),
        },
    },
    sign_out: SignOut::Args(&["logout"]),
    clear_env: &[
        "OPENAI_API_KEY",
        "CODEX_API_KEY",
        "CODEX_ACCESS_TOKEN",
        "CODEX_CA_CERTIFICATE",
        "SSL_CERT_FILE",
        "CODEX_PATH",
        "CODEX_CONFIG",
        "MODEL_PROVIDER",
        "DEFAULT_AUTH_REQUEST",
        "INITIAL_AGENT_MODE",
        "NO_BROWSER",
        "APP_SERVER_LOGS",
    ],
    fixed_env: &[],
    fixed_config: Some(FixedConfig {
        file: "config.toml",
        key: "cli_auth_credentials_store",
        value: "file",
    }),
    systems: &[Os::Linux, Os::Macos],
};

static KIMI: AccountSpec = AccountSpec {
    program: None,
    home_var: "KIMI_CODE_HOME",
    sign_in: &["login"],
    status: StatusProbe {
        args: &["provider", "list"],
        signed_in: Answer {
            exit: 0,
            line: Some("managed:kimi-code  type=kimi"),
        },
        signed_out: Answer {
            exit: 0,
            line: Some("No providers configured."),
        },
    },
    sign_out: SignOut::ClearFolder,
    clear_env: &[
        "KIMI_API_KEY",
        "KIMI_BASE_URL",
        "KIMI_CODE_BASE_URL",
        "KIMI_CODE_OAUTH_HOST",
        "KIMI_OAUTH_HOST",
        "KIMI_CODE_CUSTOM_HEADERS",
        "KIMI_CODE_REGION_MARKER",
        "KIMI_MODEL_*",
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_BASE_URL",
        "OPENAI_API_KEY",
        "OPENAI_BASE_URL",
        "AWS_BEARER_TOKEN_BEDROCK",
        "AWS_REGION",
        "AWS_DEFAULT_REGION",
        "AWS_PROFILE",
        "AWS_BEDROCK_BASE_URL",
        "GOOGLE_API_KEY",
        "VERTEXAI_API_KEY",
        "GOOGLE_CLOUD_PROJECT",
        "GOOGLE_CLOUD_LOCATION",
        "GOOGLE_APPLICATION_CREDENTIALS",
    ],
    fixed_env: &[],
    fixed_config: None,
    systems: &[Os::Linux, Os::Macos],
};

static ROWS: [AgentRow; 7] = [
    // Its npm package moved to `@agentclientprotocol/codex-acp`.
    AgentRow {
        id: "codex-acp",
        programs: &["codex-acp"],
        args: &[],
        hint: "npm",
        licence: "Apache-2.0",
        account: Some(&CODEX),
    },
    AgentRow {
        id: "gemini",
        programs: &["gemini"],
        args: &["--acp"],
        hint: "npm",
        licence: "Apache-2.0",
        account: None,
    },
    AgentRow {
        id: "copilot",
        programs: &["copilot"],
        args: &["--acp", "--stdio"],
        hint: "npm",
        licence: PROPRIETARY,
        account: None,
    },
    AgentRow {
        id: "opencode",
        programs: &["opencode"],
        args: &["acp"],
        hint: "npm",
        licence: "MIT",
        account: None,
    },
    AgentRow {
        id: "qwen",
        programs: &["qwen"],
        args: &["--acp"],
        hint: "npm",
        licence: "Apache-2.0",
        account: None,
    },
    AgentRow {
        id: "vibe-acp",
        programs: &["vibe-acp"],
        args: &[],
        hint: "uv",
        licence: "Apache-2.0",
        account: None,
    },
    AgentRow {
        id: "kimi",
        programs: &["kimi"],
        args: &["acp"],
        hint: "npm",
        licence: "MIT",
        account: Some(&KIMI),
    },
];

pub fn rows() -> &'static [AgentRow] {
    &ROWS
}
