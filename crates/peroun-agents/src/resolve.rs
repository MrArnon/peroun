use std::ffi::OsStr;
use std::path::PathBuf;

use serde::Serialize;

use crate::custom::{command_line, custom_agent, is_runnable, program_refusal};
use crate::rows::rows;
use crate::settings::AgentSettings;
use crate::table::{command, find, row};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub agent_id: String,
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolved {
    Ready(Launch),
    NeedsConsent(Launch),
    NotFound { hint: String },
    Refused { reason: String },
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    pub command: String,
    pub found: Option<String>,
    pub chosen: Option<String>,
    pub hint: Option<String>,
    pub licence: Option<String>,
    pub custom: bool,
    pub consented: bool,
}

pub fn resolve(s: &AgentSettings, id: &str, path: &OsStr, pathext: Option<&OsStr>) -> Resolved {
    let launch = if let Some(row) = row(id) {
        let chosen = s.chosen.get(id);
        if let Some(line) = chosen.and_then(|p| program_refusal(p)) {
            return refused(line);
        }
        let program = chosen
            .filter(|p| is_runnable(p))
            .cloned()
            .or_else(|| find(row, path, pathext));
        let Some(program) = program else {
            return Resolved::NotFound {
                hint: row.hint.to_string(),
            };
        };
        if let Some(line) = program_refusal(&program) {
            return refused(line);
        }
        Launch {
            agent_id: id.to_string(),
            name: command(row),
            program,
            args: row.args.iter().map(|a| a.to_string()).collect(),
        }
    } else if let Some(agent) = custom_agent(s, id) {
        if let Some(line) = program_refusal(&agent.program) {
            return refused(line);
        }
        if !is_runnable(&agent.program) {
            return Resolved::NotFound {
                hint: String::new(),
            };
        }
        Launch {
            agent_id: id.to_string(),
            name: agent.name.clone(),
            program: agent.program.clone(),
            args: agent.args.clone(),
        }
    } else {
        return Resolved::Unknown;
    };
    if s.is_consented(&launch.program) {
        Resolved::Ready(launch)
    } else {
        Resolved::NeedsConsent(launch)
    }
}

fn refused(line: &str) -> Resolved {
    Resolved::Refused {
        reason: line.to_string(),
    }
}

/// The rows in order, then the custom agents in id order.
pub fn infos(s: &AgentSettings, path: &OsStr, pathext: Option<&OsStr>) -> Vec<AgentInfo> {
    let mut custom: Vec<_> = s.custom.iter().collect();
    custom.sort_by_key(|c| (custom_number(&c.id), c.id.clone()));
    let rows = rows().iter().map(|row| {
        let (found, consented) = found(s, row.id, path, pathext);
        AgentInfo {
            id: row.id.to_string(),
            name: command(row),
            command: command(row),
            found,
            chosen: s.chosen.get(row.id).map(|p| text(p)),
            hint: Some(row.hint.to_string()),
            licence: Some(row.licence.to_string()),
            custom: false,
            consented,
        }
    });
    let custom = custom.into_iter().map(|agent| {
        let (found, consented) = found(s, &agent.id, path, pathext);
        AgentInfo {
            id: agent.id.clone(),
            name: agent.name.clone(),
            command: command_line(&agent.program, &agent.args),
            found,
            chosen: None,
            hint: None,
            licence: None,
            custom: true,
            consented,
        }
    });
    rows.chain(custom).collect()
}

pub fn info(
    s: &AgentSettings,
    id: &str,
    path: &OsStr,
    pathext: Option<&OsStr>,
) -> Option<AgentInfo> {
    infos(s, path, pathext)
        .into_iter()
        .find(|info| info.id == id)
}

fn found(
    s: &AgentSettings,
    id: &str,
    path: &OsStr,
    pathext: Option<&OsStr>,
) -> (Option<String>, bool) {
    match resolve(s, id, path, pathext) {
        Resolved::Ready(launch) => (Some(text(&launch.program)), true),
        Resolved::NeedsConsent(launch) => (Some(text(&launch.program)), false),
        _ => (None, false),
    }
}

fn custom_number(id: &str) -> u32 {
    id.strip_prefix("custom-")
        .and_then(|n| n.parse().ok())
        .unwrap_or(u32::MAX)
}

fn text(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}
