//! The Node.js status the page's Node panel shows.

use std::path::Path;
use std::time::Duration;

use peroun_paths::node::{self, NodeState};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeStatus {
    pub state: String,
    pub path: Option<String>,
    pub version: Option<String>,
    pub major: Option<u32>,
    pub end_of_life: Option<String>,
    pub searched: Vec<String>,
}

pub fn status_of(path: Option<&Path>, _timeout: Duration, today: (i32, u32, u32)) -> NodeStatus {
    let state = if path.is_some() {
        NodeState::Ok
    } else {
        node::grade(None, false, today)
    };
    NodeStatus {
        state: state.as_str().to_string(),
        path: path.map(|p| p.display().to_string()),
        version: None,
        major: None,
        end_of_life: None,
        searched: Vec::new(),
    }
}

#[tauri::command]
pub fn node_status(recheck: bool) -> NodeStatus {
    let _ = recheck;
    NodeStatus {
        state: NodeState::Ok.as_str().to_string(),
        path: None,
        version: None,
        major: None,
        end_of_life: None,
        searched: Vec::new(),
    }
}
