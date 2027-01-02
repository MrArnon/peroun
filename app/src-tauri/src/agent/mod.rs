pub mod acp;
mod answers;
pub mod commands;
pub mod connection_start;
pub mod host;
pub(crate) mod rewind;
mod rpc;

pub use answers::{ForkAnswer, RewindAnswer};
pub use commands::{
    AGENT_NOT_FOUND, AgentStartRequest, AgentState, GitInitGuard, agent_not_found_in, build_host,
    git_init_notice, git_init_notice_with, sidecar_script,
};
pub use host::{
    AgentHost, AgentPid, LiveSession, PERMISSION_MODES, PromptInput, SidecarSpec, StartRequest,
    drop_disallowed_mode_updates, valid_mcp_name, valid_permission_mode,
};
pub use rewind::{SHOWN_FILES, fork_mode, rewind_body};
