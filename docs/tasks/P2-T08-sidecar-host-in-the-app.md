---
id: P2-T08
title: "Sidecar host in the app"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T02, P2-T07]
test_commit: 2bc6f4a
feat_commit: null
---

# P2-T08: Sidecar host in the app

**Files:** `app/src-tauri/src/agent/{mod.rs,host.rs,rpc.rs,commands.rs}`, `app/src-tauri/src/ipc.rs`,
`app/ui/src/api.ts`; Tests: `app/src-tauri/tests/agent_host.rs`, fixture `app/src-tauri/tests/fake-sidecar.mjs`.

**Interfaces (Produces):**

```rust
pub struct SidecarSpec { pub node: PathBuf, pub script: PathBuf, pub env: Vec<(String, String)> }
pub struct StartRequest { pub cwd: String, pub resume_id: Option<String>,
    pub permission_mode: Option<String>, pub profile_id: Option<String> }
pub struct LiveSession { pub key: String, pub cwd: String, pub resume_id: Option<String>,
    pub agent_session_id: Option<String>, pub profile_id: Option<String>, pub state: String }
pub struct AgentHost;
impl AgentHost {
    pub fn new(spec: SidecarSpec, emit: impl Fn(&str, serde_json::Value) + Send + Sync + 'static) -> AgentHost;
    pub fn start(&self, req: StartRequest, claude: &Path, settings: Option<serde_json::Value>) -> Result<String, String>;
    pub fn prompt(&self, key: &str, text: &str) -> Result<(), String>;
    pub fn interrupt(&self, key: &str) -> Result<(), String>;
    pub fn set_mode(&self, key: &str, mode: &str) -> Result<(), String>;
    pub fn respond(&self, key: &str, request_id: &str, response: serde_json::Value) -> Result<(), String>;
    pub fn close(&self, key: &str) -> Result<(), String>;
    pub fn list(&self) -> Vec<LiveSession>;
}
```

Tauri commands `agent_start`, `agent_prompt`, `agent_interrupt`, `agent_set_mode`, `agent_respond`,
`agent_close`, `agent_list`; event `agent-event` with payload `{ sessionKey, event }` (event as
received). UI `api.ts` gains the matching named functions and `onAgentEvent(cb) => unlisten`.

**Behaviour:** The host starts the sidecar lazily on the first `start`, using `find_node` on the
login-merged `Env` and the script `sidecar/dist/main.js` (dev) or the bundled path (Plan 7). Session
keys are `s-<n>`. Each request waits at most 30 s for its response. The host tracks
`agent_session_id` from `ready` and `state` (`starting`, `ready`, `running` between `prompt` and
`turnEnd`, `waiting` while a request is pending, `closed`). If the sidecar exits, every live
session gets an `agent-event` `closed` with reason `"agent process exited"` and the next `start`
spawns a new sidecar. Node missing → `start` fails with "Node.js not found" and where it looked.

**Tests (with `fake-sidecar.mjs`, a script that speaks the protocol and can be told to crash):**
`start_returns_key_and_forwards_events`, `prompt_sets_running_until_turn_end`,
`respond_is_forwarded`, `request_timeout_errors`, `sidecar_crash_closes_sessions_and_restarts`,
`events_never_cross_sessions`, `node_missing_error_names_locations`.
