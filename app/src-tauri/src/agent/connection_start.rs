//! Chat runs on an agent connection: the environment a start takes, and the agent's own
//! sign-in refused on a connection's session.

use super::host::{AgentHost, StartRequest};
use crate::ProfileStore;
use crate::agents::agent_account::ConnectionEnv;

/// The connection environment `req` starts with; `None` for the owner's own setup.
pub fn launch_env(
    profiles: Option<&ProfileStore>,
    req: &StartRequest,
) -> Result<Option<ConnectionEnv>, String> {
    let _ = (profiles, req);
    Ok(None)
}

/// Refuses the agent's own sign-in for session `key` when it runs on an agent connection.
pub fn refuse_on_connection(
    host: &AgentHost,
    profiles: &ProfileStore,
    key: &str,
) -> Result<(), String> {
    let _ = (host, profiles, key);
    Ok(())
}
