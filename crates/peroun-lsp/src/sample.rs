//! Drives one real server over a sample project, for the language tasks.

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use crate::server::{Server, ServerConfig, ServerEvent};
use crate::table::{Row, row_for};
use crate::types::{Diagnostic, Location, Position};

const INIT_TIMEOUT: Duration = Duration::from_secs(30);
const WAIT: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(1);

pub struct SampleOutcome {
    pub diagnostics: Vec<Diagnostic>,
    pub definition: Vec<Location>,
    pub output: String,
}

fn uri_of(path: &Path) -> Result<String, String> {
    let path = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    url::Url::from_file_path(&path)
        .map(|u| u.to_string())
        .map_err(|()| format!("{} is not a local path", path.display()))
}

fn wait_ready(server: &Server, events: &Receiver<ServerEvent>) -> Result<(), String> {
    let deadline = Instant::now() + INIT_TIMEOUT + RETRY;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match events.recv_timeout(left) {
            Ok(ServerEvent::Ready) => return Ok(()),
            Ok(ServerEvent::Exited { reason }) => {
                return Err(format!("{reason}\n{}", server.output()));
            }
            Ok(_) => {}
            Err(_) => return Err(format!("No answer to initialize\n{}", server.output())),
        }
    }
}

/// The first non-empty diagnostics for `uri` within 60 s; none if the server sends none.
fn wait_diagnostics(
    server: &Server,
    events: &Receiver<ServerEvent>,
    uri: &str,
) -> Result<Vec<Diagnostic>, String> {
    let deadline = Instant::now() + WAIT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match events.recv_timeout(left) {
            Ok(ServerEvent::Diagnostics { uri: u, items, .. }) if u == uri && !items.is_empty() => {
                return Ok(items);
            }
            Ok(ServerEvent::Exited { reason }) => {
                return Err(format!("{reason}\n{}", server.output()));
            }
            Ok(_) => {}
            Err(_) => return Ok(Vec::new()),
        }
    }
}

/// Starts the row's server on `project`, opens `file`, waits for its diagnostics, asks for the
/// definition at `call` when given, shuts the server down and answers what it saw.
pub fn check(
    row: &Row,
    program: &Path,
    project: &Path,
    file: &Path,
    call: Option<Position>,
) -> Result<SampleOutcome, String> {
    let language_id = row_for(std::slice::from_ref(row), file)
        .map(|(_, id)| id)
        .ok_or_else(|| format!("{} has no language in the row", file.display()))?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let uri = uri_of(file)?;
    let root = project
        .canonicalize()
        .map_err(|e| format!("{}: {e}", project.display()))?;
    let config = ServerConfig {
        program: program.to_path_buf(),
        args: row.args.iter().map(|a| (*a).to_string()).collect(),
        root,
        env: std::env::vars().collect(),
        settings: (row.settings)(),
        init_options: (row.init_options)(),
        init_timeout: INIT_TIMEOUT,
    };
    let (tx, events) = mpsc::channel();
    let server = Server::start(config, tx)?;
    wait_ready(&server, &events)?;
    server.open(&uri, language_id, 1, &text);
    let diagnostics = wait_diagnostics(&server, &events, &uri)?;
    let mut definition = Vec::new();
    if let Some(at) = call {
        let deadline = Instant::now() + WAIT;
        loop {
            let started = Instant::now();
            definition = server.definition(&uri, at);
            if !definition.is_empty() || Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(RETRY.saturating_sub(started.elapsed()));
        }
    }
    let output = server.output();
    server.shutdown();
    Ok(SampleOutcome {
        diagnostics,
        definition,
        output,
    })
}
