use std::path::Path;

use peroun_cli::command::{CliCommand, PluginId, Scope};
use peroun_cli::mcp::redact_detail;
use peroun_cli::run::Output;
use peroun_cli::text::{clean, clean_line};
use peroun_cli::{
    Marketplace, Plugin, PluginDetails, PluginList, PluginScope, parse_marketplace_list,
    parse_plugin_details, parse_plugin_list,
};
use serde_json::{Value, json};

use super::consent::{ConsentRequest, scope_phrase};
use super::core::Ctx;
use super::errors::{self, ErrorCode, JobError, needs_terminal, shown};
use super::folders::canonical;
use crate::config::confirm::{confirm_fits, confirm_text};
use crate::config::consent::plugin_on_change;
use crate::config::types::TEXT_CONFIRM_TOO_LONG;

const DESCRIPTION_LIMIT: usize = 2000;
const ERROR_LIMIT: usize = 500;
const NAME_LIMIT: usize = 200;
const SOURCE_LIMIT: usize = 2048;

fn redacted_text(text: &str, limit: usize) -> String {
    let lines: Vec<String> = errors::lines(text).map(redact_detail).collect();
    clean(lines.join("\n").trim(), limit)
}

fn redact_plugin(p: &mut Plugin) {
    p.description = p
        .description
        .take()
        .map(|d| redacted_text(&d, DESCRIPTION_LIMIT));
    for e in &mut p.errors {
        *e = clean_line(&redact_detail(e), ERROR_LIMIT);
    }
}

fn redact_list(list: &mut PluginList) {
    list.installed.iter_mut().for_each(redact_plugin);
    for a in &mut list.available {
        a.description = a
            .description
            .take()
            .map(|d| redacted_text(&d, DESCRIPTION_LIMIT));
    }
}

/// The installed and available plugins, as the agent prints them, before any filter.
fn raw_list(ctx: &Ctx, available: bool, cwd: &Path) -> Result<PluginList, JobError> {
    let out = ctx.run_ok(&CliCommand::PluginList { available }, cwd)?;
    parse_plugin_list(&out.stdout).map_err(|_| JobError::parse())
}

/// Rows without a folder, plus, when `folder` is given, the rows of that folder.
fn keep_folder(list: &mut PluginList, folder: Option<&Path>) {
    list.installed.retain(|p| match &p.project_path {
        None => true,
        Some(path) => folder.is_some_and(|f| canonical(Path::new(path)).as_deref() == Some(f)),
    });
}

pub(crate) fn list(
    ctx: &Ctx,
    available: bool,
    cwd: &Path,
    folder: Option<&Path>,
) -> Result<PluginList, JobError> {
    let mut list = raw_list(ctx, available, cwd)?;
    keep_folder(&mut list, folder);
    redact_list(&mut list);
    Ok(list)
}

pub(crate) fn details(ctx: &Ctx, id: PluginId, cwd: &Path) -> Result<PluginDetails, JobError> {
    let out = ctx.run_ok(&CliCommand::PluginDetails { id }, cwd)?;
    let mut details = parse_plugin_details(&String::from_utf8_lossy(&out.stdout));
    for c in &mut details.components {
        c.name = clean_line(&redact_detail(&c.name), NAME_LIMIT);
    }
    Ok(details)
}

pub(crate) fn marketplaces(ctx: &Ctx) -> Result<Vec<Marketplace>, JobError> {
    let out = ctx.run_ok(&CliCommand::MarketplaceList, &ctx.home)?;
    let mut list = parse_marketplace_list(&String::from_utf8_lossy(&out.stdout));
    for m in &mut list {
        m.source = clean_line(&redact_detail(&m.source), SOURCE_LIMIT);
    }
    Ok(list)
}

/// The `message` of the JSON object on the last non-empty stdout line, else that line.
pub(crate) fn message(out: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let last = errors::lines(&stdout)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .last();
    let text = match last {
        None => String::new(),
        Some(line) => match serde_json::from_str::<Value>(line) {
            Ok(Value::Object(object)) => match object.get("message") {
                Some(Value::String(m)) => m.clone(),
                _ => line.to_string(),
            },
            _ => line.to_string(),
        },
    };
    json!({ "message": shown(&text) })
}

fn rank(scope: PluginScope) -> u8 {
    match scope {
        PluginScope::Local => 0,
        PluginScope::Project => 1,
        PluginScope::User => 2,
        PluginScope::Managed => 3,
        PluginScope::Other => 4,
    }
}

fn same_scope(row: PluginScope, scope: Scope) -> bool {
    matches!(
        (row, scope),
        (PluginScope::User, Scope::User)
            | (PluginScope::Project, Scope::Project)
            | (PluginScope::Local, Scope::Local)
    )
}

/// A local request also matches a wider install, which it then turns on or off for one person.
fn installed_here(rows: &[Plugin], id: &str, scope: Option<Scope>) -> bool {
    rows.iter().filter(|p| p.id == id).any(|p| match scope {
        None => true,
        Some(Scope::Local) => matches!(
            p.scope,
            PluginScope::Local | PluginScope::Project | PluginScope::User
        ),
        Some(scope) => same_scope(p.scope, scope),
    })
}

fn effective(rows: &[Plugin], id: &str) -> Option<bool> {
    rows.iter()
        .filter(|p| p.id == id)
        .min_by_key(|p| rank(p.scope))
        .map(|p| p.enabled)
}

fn folder_rows(ctx: &Ctx, cwd: &Path, folder: Option<&Path>) -> Result<Vec<Plugin>, JobError> {
    let mut list = raw_list(ctx, false, cwd)?;
    keep_folder(&mut list, folder);
    Ok(list.installed)
}

fn switch(
    ctx: &Ctx,
    cmd: &CliCommand,
    id: &str,
    scope: Option<Scope>,
    on: bool,
    cwd: &Path,
    folder: Option<&Path>,
) -> Result<Value, JobError> {
    if !installed_here(&folder_rows(ctx, cwd, folder)?, id, scope) {
        return Err(JobError::invalid("This plugin is not installed here"));
    }
    if on {
        let change = plugin_on_change(id, scope);
        if !confirm_fits(&confirm_text(&[change])) {
            return Err(JobError::invalid(TEXT_CONFIRM_TOO_LONG));
        }
        let request = ConsentRequest::TurnOnPlugin {
            id: id.to_string(),
            scope,
        };
        if !ctx.consent.confirm(&request) {
            return Err(JobError::declined());
        }
    }
    let out = ctx.run_ok(cmd, cwd)?;
    if effective(&folder_rows(ctx, cwd, folder)?, id) != Some(on) {
        return Err(JobError::new(
            ErrorCode::Failed,
            "The agent did not change the plugin",
        ));
    }
    Ok(message(&out))
}

pub(crate) fn act(
    ctx: &Ctx,
    cmd: CliCommand,
    cwd: &Path,
    folder: Option<&Path>,
) -> Result<Value, JobError> {
    match &cmd {
        CliCommand::PluginInstall { id, scope } => {
            let request = ConsentRequest::InstallPlugin {
                id: id.as_str().to_string(),
                scope: *scope,
            };
            if !ctx.consent.confirm(&request) {
                return Err(JobError::declined());
            }
            let out = ctx.run(&cmd, cwd)?;
            match out.success() {
                true => Ok(message(&out)),
                false if needs_terminal(&out) => Err(JobError::needs_terminal()),
                false => Err(JobError::failed(&out)),
            }
        }
        CliCommand::PluginUninstall { .. } | CliCommand::PluginUpdate { .. } => {
            Ok(message(&ctx.run_ok(&cmd, cwd)?))
        }
        CliCommand::PluginEnable { id, scope } => {
            switch(ctx, &cmd, id.as_str(), *scope, true, cwd, folder)
        }
        CliCommand::PluginDisable { id, scope } => {
            switch(ctx, &cmd, id.as_str(), *scope, false, cwd, folder)
        }
        _ => Err(JobError::invalid("Choose a plugin action")),
    }
}

fn row_phrase(scope: PluginScope) -> &'static str {
    match scope {
        PluginScope::User => scope_phrase(Scope::User),
        PluginScope::Project => scope_phrase(Scope::Project),
        PluginScope::Local => scope_phrase(Scope::Local),
        PluginScope::Managed => "managed settings",
        PluginScope::Other => "another scope",
    }
}

/// One line per installed plugin from `marketplace`, in every scope and folder.
fn taken_by(rows: &[Plugin], marketplace: &str) -> Vec<String> {
    rows.iter()
        .filter(|p| p.marketplace == marketplace)
        .map(|p| match &p.project_path {
            Some(path) => format!("{}: {} ({path})", p.id, row_phrase(p.scope)),
            None => format!("{}: {}", p.id, row_phrase(p.scope)),
        })
        .collect()
}

pub(crate) fn marketplace_act(ctx: &Ctx, cmd: CliCommand) -> Result<Value, JobError> {
    if let CliCommand::MarketplaceRemove { name } = &cmd {
        let rows = raw_list(ctx, false, &ctx.home)?.installed;
        let request = ConsentRequest::RemoveMarketplace {
            name: name.as_str().to_string(),
            plugins: taken_by(&rows, name.as_str()),
        };
        if !ctx.consent.confirm(&request) {
            return Err(JobError::declined());
        }
    }
    Ok(message(&ctx.run_ok(&cmd, &ctx.home)?))
}
