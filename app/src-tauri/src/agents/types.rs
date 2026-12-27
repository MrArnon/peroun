use peroun_agents::resolve::AgentInfo;
use serde::Serialize;

/// What one refresh of an agent's listed sessions found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryReport {
    pub supported: bool,
    pub count: u32,
    pub truncated: bool,
    pub dropped: u32,
}

/// `notice`: the settings could not be read and were reset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentList {
    pub agents: Vec<AgentInfo>,
    pub notice: Option<String>,
}
