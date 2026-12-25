use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use peroun_cli::command::{CliCommand, Name, Scope};
use peroun_cli::mcp::{
    MASK, McpScope, Transport, holds_secret, parse_mcp_get, parse_mcp_list, redact_args,
};
use peroun_cli::mcp_spec::{McpSpec, add_json, split_json};
use peroun_cli::text::clean_line;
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
                .field("command", &redact_args(std::slice::from_ref(command)))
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
    // The command is checked with the arguments: both are kept in clear.
    let (url, args, env_names, header_names) = match &spec {
        McpSpec::Stdio {
            command,
            args,
            env_names,
        } => (
            None,
            std::iter::once(command).chain(args).cloned().collect(),
            env_names.clone(),
            vec![],
        ),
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
            command: redact_args(std::slice::from_ref(command)).concat(),
            args: redact_args(args),
        });
    }
    let named = !env_names.is_empty() || !header_names.is_empty();
    let helper = if named {
        ctx.mcp_helper()?
    } else {
        std::path::PathBuf::new()
    };
    let entry = named.then(peroun_secrets::new_mcp_entry_id);
    let server_json = add_json(&spec, entry.as_deref(), &helper)?;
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

const UNFINISHED: &str = "The agent did not finish; check the server list.";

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
    let _adding = ctx.start_adding(&entry);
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
    if let Err(why) = ctx.settings.update(|s| s.add_record(record)) {
        let _ = delete_mcp(store, &entry);
        return Err(failed(
            &why.message_or("Could not record the keychain entry"),
        ));
    }
    match ctx.run_ok(&plan.cmd, &plan.cwd) {
        Ok(out) => Ok(message(&out)),
        // The agent may have saved the server before it was stopped, so its values stay; a later
        // list that does not show it deletes them.
        Err(error) if matches!(error.code, ErrorCode::Timeout | ErrorCode::TooLarge) => {
            Err(JobError::new(error.code, UNFINISHED))
        }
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

fn record_for(ctx: &Ctx, name: &str, scope: McpScope, cwd: &Path) -> Option<KeychainRecord> {
    let scope = scope_of(scope)?;
    let folder = record_folder(scope, cwd);
    ctx.settings
        .read(|s| s.record(name, scope, folder.as_deref()).cloned())
}

/// Every line before the diagnostics was a server row or a banner, so the list is whole.
fn whole_list(stdout: &str, skipped: usize) -> bool {
    let banners = stdout
        .lines()
        .map(|line| clean_line(line.trim_end(), 64))
        .take_while(|line| !line.starts_with("MCP config diagnostics"))
        .filter(|line| {
            line.starts_with("Checking MCP server health") || line.starts_with("No MCP servers")
        })
        .count();
    skipped == banners
}

/// Records this folder's list can vouch for, taken before it runs; an add still running is left
/// out, since its server may not be saved yet.
fn prunable(ctx: &Ctx, cwd: &Path) -> Vec<KeychainRecord> {
    let here = cwd.to_string_lossy();
    let adding = ctx.adding();
    ctx.settings.read(|s| {
        s.records()
            .iter()
            .filter(|r| r.folder.as_deref().is_none_or(|f| f == here))
            .filter(|r| !adding.contains(&r.entry))
            .cloned()
            .collect()
    })
}

/// Deletes the entries of servers that are gone; a record whose entry cannot be deleted stays.
fn prune(ctx: &Ctx, records: Vec<KeychainRecord>, listed: &[&str]) {
    let gone: Vec<String> = records
        .into_iter()
        .filter(|r| !listed.contains(&r.server.as_str()))
        .filter(|r| delete_mcp(ctx.secrets.as_ref(), &r.entry).is_ok())
        .map(|r| r.entry)
        .collect();
    if !gone.is_empty() {
        let _ = ctx.settings.update(|s| {
            for entry in &gone {
                s.drop_entry(entry);
            }
        });
    }
}

pub(crate) fn list(ctx: &Ctx, cwd: &Path) -> Result<Value, JobError> {
    let records = prunable(ctx, cwd);
    let out = ctx.run_ok(&CliCommand::McpList, cwd)?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let list = parse_mcp_list(&stdout);
    if whole_list(&stdout, list.skipped) {
        let names: Vec<&str> = list.servers.iter().map(|s| s.name.as_str()).collect();
        prune(ctx, records, &names);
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
    if let Some(record) = record_for(ctx, &details.name, details.scope, cwd) {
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
