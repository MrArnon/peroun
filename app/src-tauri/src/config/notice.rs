//! Telling open sessions that their configuration changed.

use tauri::{AppHandle, Manager};

use super::types::{Reach, Written};
use crate::LiveSession;
use crate::agent::{AgentHost, AgentState};

/// The keys of the sessions the write reaches.
pub fn reached(_written: &Written, _live: &[LiveSession]) -> Vec<String> {
    Vec::new()
}

pub fn reach_of(_written: &Written, _live: &[LiveSession]) -> Reach {
    Reach::default()
}

pub fn announce_with(_host: &AgentHost, _live: &[LiveSession], _written: &Written) {}

pub fn announce(app: &AppHandle, written: &Written) {
    let Some(agents) = app.try_state::<AgentState>() else {
        return;
    };
    let live = agents.list();
    if !live.is_empty() {
        announce_with(agents.host(), &live, written);
    }
}
