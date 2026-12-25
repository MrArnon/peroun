use serde::Serialize;

use super::LiveSession;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum RewindAnswer {
    Cancelled,
    Unavailable {
        reason: String,
    },
    #[serde(rename_all = "camelCase")]
    Rewound {
        files_changed: Vec<String>,
        insertions: u64,
        deletions: u64,
        skipped: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum ForkAnswer {
    Cancelled,
    Unavailable {
        reason: String,
    },
    Forked {
        session: LiveSession,
        rewound: Option<RewindAnswer>,
    },
}
