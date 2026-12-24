use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use peroun_cli::command::{CliCommand, Name, Scope};
use peroun_cli::mcp::{
    MASK, McpScope, Transport, holds_secret, parse_mcp_get, parse_mcp_list, redact_args,
};
use peroun_cli::mcp_spec::{McpSpec, add_json, split_json};
use peroun_secrets::{McpSecrets, delete_mcp, save_mcp};
use serde_json::{Value, json};

use super::consent::ConsentRequest;
use super::core::Ctx;
use super::errors::{ErrorCode, JobError};
use super::plugins::message;
use super::settings::KeychainRecord;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpAddRequest {
    pub name: String,
    pub scope: Scope,
    pub folder: Option<String>,
    pub server: McpAddServer,
}

#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum McpAddServer {
    Stdio {
        command: String,
        args: Vec<String>,
        env: Vec<SecretPair>,
    },
    Http {
        url: String,
        headers: Vec<SecretPair>,
    },
    Sse {
        url: String,
        headers: Vec<SecretPair>,
    },
    Json {
        json: String,
    },
}

#[derive(serde::Deserialize)]
pub struct SecretPair {
    pub name: String,
    pub value: String,
}

impl fmt::Debug for SecretPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecretPair")
            .field("name", &self.name)
            .field("value", &MASK)
            .finish()
    }
}

// Arguments, addresses and pasted JSON can all carry a secret, so none of them is printed.
impl fmt::Debug for McpAddServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            McpAddServer::Stdio { command, args, env } => f
                .debug_struct("Stdio")
                .field("command", command)
                .field("args", &redact_args(args))
                .field("env", env)
                .finish(),
            McpAddServer::Http { headers, .. } => web(f, "Http", headers),
            McpAddServer::Sse { headers, .. } => web(f, "Sse", headers),
            McpAddServer::Json { json } => f
                .debug_struct("Json")
                .field("json", &format_args!("<{} bytes>", json.len()))
                .finish(),
        }
    }
}

fn web(f: &mut fmt::Formatter<'_>, kind: &str, headers: &[SecretPair]) -> fmt::Result {
    f.debug_struct(kind)
        .field("url", &MASK)
        .field("headers", &headers)
        .finish()
}

impl fmt::Debug for McpAddRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McpAddRequest")
            .field("name", &self.name)
            .field("scope", &self.scope)
            .field("folder", &self.folder)
            .field("server", &self.server)
            .finish()
    }
}

fn split_pairs(pairs: Vec<SecretPair>) -> (Vec<String>, BTreeMap<String, String>) {
    let names = pairs.iter().map(|p| p.name.clone()).collect();
    let values = pairs.into_iter().map(|p| (p.name, p.value)).collect();
    (names, values)
}

/// The names-only spec and the values for the keychain; duplicate names fail validation.
fn spec_of(server: McpAddServer) -> Result<(McpSpec, McpSecrets), JobError> {
    let (spec, secrets) = match server {
        McpAddServer::Stdio { command, args, env } => {
            let (env_names, env) = split_pairs(env);
            let spec = McpSpec::Stdio {
                command,
                args,
                env_names,
            };
            (
                spec,
                McpSecrets {
                    env,
                    ..McpSecrets::default()
                },
            )
        }
        McpAddServer::Http { url, headers } => {
            let (header_names, headers) = split_pairs(headers);
            let spec = McpSpec::Http { url, header_names };
            (
                spec,
                McpSecrets {
                    headers,
                    ..McpSecrets::default()
                },
            )
        }
        McpAddServer::Sse { url, headers } => {
            let (header_names, headers) = split_pairs(headers);
            let spec = McpSpec::Sse { url, header_names };
            (
                spec,
                McpSecrets {
                    headers,
                    ..McpSecrets::default()
                },
            )
        }
        McpAddServer::Json { json } => split_json(&json)?,
    };
    spec.validate()?;
    if !secrets.is_sendable() {
        return Err(JobError::invalid(
            "a value holds characters that cannot be sent",
        ));
    }
    Ok((spec, secrets))
}

/// Where a record lives: user scope has no folder, whatever folder the UI has chosen.
pub(crate) fn record_folder(scope: Scope, cwd: &Path) -> Option<String> {
    match scope {
        Scope::User => None,
        Scope::Project | Scope::Local => Some(cwd.to_string_lossy().into_owned()),
    }
}

/// An add checked on the caller's thread; the job asks, saves and runs it.
pub(crate) struct AddPlan {
    name: String,
    scope: Scope,
    cwd: std::path::PathBuf,
    asks: Vec<ConsentRequest>,
    entry: Option<String>,
    secrets: McpSecrets,
    env_names: Vec<String>,
    header_names: Vec<String>,
    cmd: CliCommand,
}

pub(crate) fn plan_add(ctx: &Ctx, req: McpAddRequest) -> Result<AddPlan, JobError> {
    let McpAddRequest {
        name,
        scope,
        folder,
        server,
    } = req;
    let parsed = Name::parse(&name)?;
    let cwd = ctx.resolve(folder.as_deref(), Some(scope))?;
    let (spec, secrets) = spec_of(server)?;
    let (url, args, env_names, header_names) = match &spec {
        McpSpec::Stdio {
            args, env_names, ..
        } => (None, args.clone(), env_names.clone(), vec![]),
        McpSpec::Http { url, header_names } | McpSpec::Sse { url, header_names } => {
            (Some(url.as_str()), vec![], vec![], header_names.clone())
        }
    };
    let mut asks = Vec::new();
    if holds_secret(url, &args) {
        asks.push(ConsentRequest::StoreInClear { name: name.clone() });
    }
    if let McpSpec::Stdio { command, args, .. } = &spec {
        asks.push(ConsentRequest::AddProgramServer {
            name: name.clone(),
            command: command.clone(),
            args: redact_args(args),
        });
    }
    let named = !env_names.is_empty() || !header_names.is_empty();
    if named && !ctx.mcp_helper.is_absolute() {
        return Err(JobError::invalid(
            "Peroun's helper for saved values is not available",
        ));
    }
    let entry = named.then(peroun_secrets::new_mcp_entry_id);
    let server_json = add_json(&spec, entry.as_deref(), &ctx.mcp_helper)?;
    let cmd = CliCommand::mcp_add_json(parsed, &server_json, scope)?;
    Ok(AddPlan {
        name,
        scope,
        cwd,
        asks,
        entry,
        secrets,
        env_names,
        header_names,
        cmd,
    })
}

fn failed(message: &str) -> JobError {
    JobError::new(ErrorCode::Failed, message)
}

/// Asks first, keeps the values in the keychain and their record next, then adds; any failure
/// after the values were saved deletes them again.
pub(crate) fn add(ctx: &Ctx, plan: AddPlan) -> Result<Value, JobError> {
    let saved: Vec<String> = plan
        .env_names
        .iter()
        .chain(&plan.header_names)
        .cloned()
        .collect();
    let last = plan.asks.len().saturating_sub(1);
    for (i, ask) in plan.asks.iter().enumerate() {
        let granted = if i == last {
            ctx.consent.confirm_saving(ask, &saved)
        } else {
            ctx.consent.confirm(ask)
        };
        if !granted {
            return Err(JobError::declined());
        }
    }
    let Some(entry) = plan.entry else {
        return Ok(message(&ctx.run_ok(&plan.cmd, &plan.cwd)?));
    };
    let store = ctx.secrets.as_ref();
    save_mcp(store, &entry, &plan.secrets)
        .map_err(|_| failed("Could not save the values in the keychain"))?;
    let record = KeychainRecord {
        server: plan.name,
        scope: plan.scope,
        folder: record_folder(plan.scope, &plan.cwd),
        entry: entry.clone(),
        env_names: plan.env_names,
        header_names: plan.header_names,
    };
    if ctx.settings.update(|s| s.add_record(record)).is_err() {
        let _ = delete_mcp(store, &entry);
        return Err(failed("Could not record the keychain entry"));
    }
    match ctx.run_ok(&plan.cmd, &plan.cwd) {
        Ok(out) => Ok(message(&out)),
        Err(error) => {
            let _ = delete_mcp(store, &entry);
            let _ = ctx.settings.update(|s| s.drop_entry(&entry));
            Err(error)
        }
    }
}

fn scope_of(scope: McpScope) -> Option<Scope> {
    match scope {
        McpScope::User => Some(Scope::User),
        McpScope::Project => Some(Scope::Project),
        McpScope::Local => Some(Scope::Local),
        McpScope::Managed | McpScope::Plugin | McpScope::Other => None,
    }
}

fn record_for(
    ctx: &Ctx,
    name: &str,
    scope: Option<McpScope>,
    cwd: &Path,
) -> Option<KeychainRecord> {
    let scope = scope.and_then(scope_of)?;
    let folder = record_folder(scope, cwd);
    ctx.settings
        .read(|s| s.record(name, scope, folder.as_deref()).cloned())
}

pub(crate) fn list(ctx: &Ctx, cwd: &Path) -> Result<Value, JobError> {
    let out = ctx.run_ok(&CliCommand::McpList, cwd)?;
    let mut list = parse_mcp_list(&String::from_utf8_lossy(&out.stdout));
    for server in &mut list.servers {
        if record_for(ctx, &server.name, server.scope, cwd).is_some() {
            server.in_keychain = true;
        }
    }
    Ok(json!({ "servers": list.servers, "checkedAtMs": (ctx.clock)() }))
}

fn merge(names: &mut Vec<String>, more: &[String]) {
    for name in more {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
}

/// The details with the names Peroun saved for the server; no value and no entry id.
pub(crate) fn get(ctx: &Ctx, name: Name, cwd: &Path) -> Result<Value, JobError> {
    let out = ctx.run_ok(&CliCommand::McpGet { name }, cwd)?;
    let mut details =
        parse_mcp_get(&String::from_utf8_lossy(&out.stdout)).ok_or_else(JobError::parse)?;
    if let Some(record) = record_for(ctx, &details.name, Some(details.scope), cwd) {
        match details.transport {
            Transport::Stdio => merge(&mut details.env_names, &record.env_names),
            Transport::Http | Transport::Sse => {
                merge(&mut details.header_names, &record.header_names);
            }
            Transport::Other => {}
        }
        details.in_keychain = true;
    }
    Ok(serde_json::to_value(details).unwrap_or(Value::Null))
}

pub(crate) const NO_RECORD: &str =
    "Peroun has no record of this server's saved values, so they were left in the keychain.";
const NOT_DELETED: &str = "Peroun could not delete this server's saved values from the keychain.";

/// Decides from Peroun's record alone: `mcp get` would start the server.
pub(crate) fn remove(
    ctx: &Ctx,
    name: Name,
    scope: Scope,
    cwd: &Path,
    in_keychain: bool,
) -> Result<Value, JobError> {
    let folder = record_folder(scope, cwd);
    let record = ctx
        .settings
        .read(|s| s.record(name.as_str(), scope, folder.as_deref()).cloned());
    let out = ctx.run_ok(&CliCommand::McpRemove { name, scope }, cwd)?;
    let mut result = message(&out);
    let note = match record {
        Some(record) => {
            let deleted = delete_mcp(ctx.secrets.as_ref(), &record.entry).is_ok();
            let _ = ctx.settings.update(|s| s.drop_entry(&record.entry));
            (!deleted).then_some(NOT_DELETED)
        }
        None => in_keychain.then_some(NO_RECORD),
    };
    if let Some(note) = note {
        let text = result["message"].as_str().unwrap_or_default();
        let joined = if text.is_empty() {
            note.to_string()
        } else {
            format!("{text} {note}")
        };
        result["message"] = Value::String(joined);
    }
    Ok(result)
}

pub struct LoginTerminal {
    pub spec: peroun_pty::PtySpec,
    pub title: String,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginOpened {
    pub pty_id: String,
    pub hint: Option<String>,
}
