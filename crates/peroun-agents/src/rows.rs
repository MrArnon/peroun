use crate::table::AgentRow;

const PROPRIETARY: &str = "Proprietary (its makers' licence and terms)";

static ROWS: [AgentRow; 7] = [
    AgentRow {
        id: "codex-acp",
        programs: &["codex-acp"],
        args: &[],
        hint: "npm",
        licence: "Apache-2.0",
    },
    AgentRow {
        id: "gemini",
        programs: &["gemini"],
        args: &["--acp"],
        hint: "npm",
        licence: "Apache-2.0",
    },
    AgentRow {
        id: "copilot",
        programs: &["copilot"],
        args: &["--acp", "--stdio"],
        hint: "npm",
        licence: PROPRIETARY,
    },
    AgentRow {
        id: "opencode",
        programs: &["opencode"],
        args: &["acp"],
        hint: "npm",
        licence: "MIT",
    },
    AgentRow {
        id: "qwen",
        programs: &["qwen"],
        args: &["--acp"],
        hint: "npm",
        licence: "Apache-2.0",
    },
    AgentRow {
        id: "vibe-acp",
        programs: &["vibe-acp"],
        args: &[],
        hint: "uv",
        licence: "Apache-2.0",
    },
    AgentRow {
        id: "kimi",
        programs: &["kimi"],
        args: &["acp"],
        hint: "npm",
        licence: "MIT",
    },
];

pub fn rows() -> &'static [AgentRow] {
    &ROWS
}
