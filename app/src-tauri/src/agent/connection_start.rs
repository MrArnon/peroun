//! Chat runs on an agent connection: the environment a start takes, and the agent's own
//! sign-in refused on a connection's session.

use super::host::{AgentHost, StartRequest};
use crate::ProfileStore;
use crate::agents::agent_account::{ConnectionEnv, connection_env, this_os, write_fixed_config};
use crate::profiles::{INHERIT_ID, ProfileKind};

const TEXT_NO_SYSTEM: &str = "This agent has no account connection on this system";
const TEXT_DELETED: &str = "This session's connection was deleted";
const TEXT_DEFAULT_ONLY: &str = "Only the default agent uses connection profiles";
const TEXT_OTHER_AGENT: &str = "This connection is for another agent";
const TEXT_SIGN_IN_HERE: &str = "Sign in to this connection in Settings, under Connections";

/// The connection environment `req` starts with; `None` for the owner's own setup.
pub fn launch_env(
    profiles: Option<&ProfileStore>,
    req: &StartRequest,
) -> Result<Option<ConnectionEnv>, String> {
    let Some(id) = req.profile_id.as_deref().filter(|id| *id != INHERIT_ID) else {
        return Ok(None);
    };
    let agent = req.agent_id.as_deref();
    let row = agent.and_then(peroun_agents::table::row);
    let spec = row.and_then(|r| peroun_agents::table::account_on(r, this_os()));
    if row.is_some_and(|r| r.account.is_some()) && spec.is_none() {
        return Err(TEXT_NO_SYSTEM.to_string());
    }
    // A resume never falls back to the owner's setup when its connection is gone.
    let store = profiles.ok_or(TEXT_DELETED)?;
    let profile = store.profile(id).map_err(|_| TEXT_DELETED.to_string())?;
    match (&profile.kind, agent) {
        (ProfileKind::AgentAccount { agent: theirs }, Some(agent)) if theirs == agent => {}
        (ProfileKind::AgentAccount { .. }, _) => return Err(TEXT_OTHER_AGENT.to_string()),
        (_, Some(_)) => return Err(TEXT_DEFAULT_ONLY.to_string()),
        (_, None) => return Ok(None),
    }
    let spec = spec.ok_or(TEXT_NO_SYSTEM)?;
    let (_, folder) = store.agent_account(id)?;
    write_fixed_config(&folder, spec)?;
    let owner: Vec<(String, String)> = std::env::vars().collect();
    Ok(Some(connection_env(&folder, spec, &owner)))
}

/// Refuses the agent's own sign-in for session `key` when it runs on an agent connection.
pub fn refuse_on_connection(
    host: &AgentHost,
    profiles: &ProfileStore,
    key: &str,
) -> Result<(), String> {
    let Some(id) = host.session_profile(key).filter(|id| id != INHERIT_ID) else {
        return Ok(());
    };
    let on_connection = match profiles.profile(&id) {
        Ok(p) => matches!(p.kind, ProfileKind::AgentAccount { .. }),
        // Another agent's session on a deleted connection still never signs the owner's setup in.
        Err(_) => host
            .list()
            .iter()
            .any(|s| s.key == key && s.agent_id.is_some()),
    };
    if on_connection {
        return Err(TEXT_SIGN_IN_HERE.to_string());
    }
    Ok(())
}
