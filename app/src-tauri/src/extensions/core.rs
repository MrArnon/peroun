use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use peroun_cli::command::{Access, CliCommand, Name, PluginId, Scope, Source};
use peroun_cli::run::{Output, RunError, RunSpec, spec_for};
use peroun_pty::PtySpec;
use serde_json::Value;

use super::consent::ConsentRequest;
use super::errors::JobError;
use super::folders;
use super::jobs::{ChangedWhat, ExtEvent, Job, JobKind, Scheduler};
use super::plugins;

pub trait Runner: Send + Sync {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError>;
}

pub struct CliRunner;

impl Runner for CliRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        peroun_cli::run::run(spec)
    }
}

pub trait Consent: Send + Sync {
    fn confirm(&self, request: &ConsentRequest) -> bool;

    /// [`Consent::confirm`] for a change that also keeps values in the keychain; `saved` holds
    /// their names, never a value.
    fn confirm_saving(&self, request: &ConsentRequest, saved: &[String]) -> bool {
        let _ = saved;
        self.confirm(request)
    }
}

pub type KnownFolders = Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync>;

pub struct CoreConfig {
    pub program: Option<PathBuf>,
    pub home: PathBuf,
    pub env_extra: Vec<(String, String)>,
    pub runner: Arc<dyn Runner>,
    pub consent: Arc<dyn Consent>,
    pub known: KnownFolders,
    pub emit: Arc<dyn Fn(ExtEvent) + Send + Sync>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginActionRequest {
    pub action: PluginAction,
    pub id: String,
    pub scope: Option<Scope>,
    pub folder: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginAction {
    Install,
    Uninstall,
    Enable,
    Disable,
    Update,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceActionRequest {
    pub action: MarketplaceAction,
    pub name: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarketplaceAction {
    Add,
    Remove,
    Update,
}

fn plugin_command(
    action: PluginAction,
    id: PluginId,
    scope: Option<Scope>,
) -> Result<CliCommand, JobError> {
    let required = || scope.ok_or_else(|| JobError::invalid("Choose a scope"));
    Ok(match action {
        PluginAction::Install => CliCommand::PluginInstall {
            id,
            scope: required()?,
        },
        PluginAction::Uninstall => CliCommand::PluginUninstall {
            id,
            scope: required()?,
        },
        PluginAction::Enable => CliCommand::PluginEnable { id, scope },
        PluginAction::Disable => CliCommand::PluginDisable { id, scope },
        PluginAction::Update => CliCommand::PluginUpdate { id, scope },
    })
}

/// What a job needs from the core, shared with the threads that run it.
pub(crate) struct Ctx {
    program: Option<PathBuf>,
    pub home: PathBuf,
    env_extra: Vec<(String, String)>,
    runner: Arc<dyn Runner>,
    pub consent: Arc<dyn Consent>,
    known: KnownFolders,
}

impl Ctx {
    pub fn known(&self) -> Vec<PathBuf> {
        (self.known)()
    }

    pub fn resolve(&self, folder: Option<&str>, scope: Option<Scope>) -> Result<PathBuf, JobError> {
        folders::resolve(folder, scope, &self.home, &self.known())
    }

    fn program(&self) -> Result<&Path, JobError> {
        self.program.as_deref().ok_or_else(JobError::not_found)
    }

    pub fn spec(&self, cmd: &CliCommand, cwd: &Path) -> Result<RunSpec, JobError> {
        let mut spec = spec_for(cmd, self.program()?, cwd);
        spec.env_set.extend(self.env_extra.iter().cloned());
        Ok(spec)
    }

    /// Runs `cmd`; a run that exits non-zero is still `Ok`.
    pub fn run(&self, cmd: &CliCommand, cwd: &Path) -> Result<Output, JobError> {
        let spec = self.spec(cmd, cwd)?;
        Ok(self.runner.run(&spec)?)
    }

    pub fn run_ok(&self, cmd: &CliCommand, cwd: &Path) -> Result<Output, JobError> {
        let out = self.run(cmd, cwd)?;
        if out.success() {
            Ok(out)
        } else {
            Err(JobError::failed(&out))
        }
    }

    fn terminal(
        &self,
        args: Vec<String>,
        cwd: PathBuf,
        cols: u16,
        rows: u16,
    ) -> Result<PtySpec, JobError> {
        Ok(PtySpec {
            program: self.program()?.to_path_buf(),
            args,
            cwd,
            env: self.env_extra.clone(),
            cols,
            rows,
        })
    }
}

pub struct ExtensionsCore {
    ctx: Arc<Ctx>,
    scheduler: Scheduler,
    next: AtomicU64,
}

const PLUGINS_CHANGED: &[ChangedWhat] = &[ChangedWhat::Plugins];
const MARKETPLACES_CHANGED: &[ChangedWhat] = &[ChangedWhat::Marketplaces, ChangedWhat::Plugins];

impl ExtensionsCore {
    pub fn new(config: CoreConfig) -> ExtensionsCore {
        let CoreConfig {
            program,
            home,
            env_extra,
            runner,
            consent,
            known,
            emit,
        } = config;
        ExtensionsCore {
            ctx: Arc::new(Ctx {
                program,
                home,
                env_extra,
                runner,
                consent,
                known,
            }),
            scheduler: Scheduler::new(emit),
            next: AtomicU64::new(0),
        }
    }

    fn submit(
        &self,
        kind: JobKind,
        access: Access,
        changes: &'static [ChangedWhat],
        work: impl FnOnce(&Ctx) -> Result<Value, JobError> + Send + 'static,
    ) -> Result<String, JobError> {
        let id = format!("job-{}", self.next.fetch_add(1, Ordering::Relaxed) + 1);
        let ctx = Arc::clone(&self.ctx);
        let job = Job {
            id: id.clone(),
            kind,
            changes,
            work: Box::new(move || work(&ctx)),
        };
        self.scheduler.submit(job, access == Access::Write)?;
        Ok(id)
    }

    pub fn folders(&self) -> Vec<String> {
        folders::known_folders(&self.ctx.known())
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }

    pub fn plugins(&self, folder: Option<&str>, available: bool) -> Result<String, JobError> {
        let cwd = self.ctx.resolve(folder, None)?;
        let filter = folder.map(|_| cwd.clone());
        let access = CliCommand::PluginList { available }.access();
        self.submit(JobKind::Plugins, access, &[], move |ctx| {
            let list = plugins::list(ctx, available, &cwd, filter.as_deref())?;
            Ok(serde_json::to_value(list).unwrap_or(Value::Null))
        })
    }

    pub fn plugin_details(&self, id: &str, folder: Option<&str>) -> Result<String, JobError> {
        let id = PluginId::parse(id)?;
        let cwd = self.ctx.resolve(folder, None)?;
        let access = CliCommand::PluginDetails { id: id.clone() }.access();
        self.submit(JobKind::PluginDetails, access, &[], move |ctx| {
            let details = plugins::details(ctx, id, &cwd)?;
            Ok(serde_json::to_value(details).unwrap_or(Value::Null))
        })
    }

    pub fn plugin_action(&self, req: PluginActionRequest) -> Result<String, JobError> {
        let cmd = plugin_command(req.action, PluginId::parse(&req.id)?, req.scope)?;
        let cwd = self.ctx.resolve(req.folder.as_deref(), req.scope)?;
        let filter = req.folder.as_ref().map(|_| cwd.clone());
        let access = cmd.access();
        self.submit(JobKind::PluginAction, access, PLUGINS_CHANGED, move |ctx| {
            plugins::act(ctx, cmd, &cwd, filter.as_deref())
        })
    }

    pub fn marketplaces(&self) -> Result<String, JobError> {
        let access = CliCommand::MarketplaceList.access();
        self.submit(JobKind::Marketplaces, access, &[], |ctx| {
            let list = plugins::marketplaces(ctx)?;
            Ok(serde_json::to_value(list).unwrap_or(Value::Null))
        })
    }

    pub fn marketplace_action(&self, req: MarketplaceActionRequest) -> Result<String, JobError> {
        let name = |name: Option<&str>| -> Result<Name, JobError> {
            Ok(Name::parse(name.ok_or_else(|| {
                JobError::invalid("Choose a marketplace")
            })?)?)
        };
        let cmd = match req.action {
            MarketplaceAction::Add => {
                let source = req
                    .source
                    .as_deref()
                    .ok_or_else(|| JobError::invalid("Enter a source"))?;
                CliCommand::MarketplaceAdd {
                    source: Source::parse(source)?,
                }
            }
            MarketplaceAction::Remove => CliCommand::MarketplaceRemove {
                name: name(req.name.as_deref())?,
            },
            MarketplaceAction::Update => CliCommand::MarketplaceUpdate {
                name: req.name.as_deref().map(|n| name(Some(n))).transpose()?,
            },
        };
        let access = cmd.access();
        self.submit(
            JobKind::MarketplaceAction,
            access,
            MARKETPLACES_CHANGED,
            move |ctx| plugins::marketplace_act(ctx, cmd),
        )
    }

    pub fn install_terminal_spec(
        &self,
        id: &str,
        scope: Scope,
        folder: Option<&str>,
        cols: u16,
        rows: u16,
    ) -> Result<(PtySpec, String), JobError> {
        let id = PluginId::parse(id)?;
        let cwd = self.ctx.resolve(folder, Some(scope))?;
        let args = ["plugin", "install", id.as_str(), "--scope", scope.as_arg()]
            .map(str::to_string)
            .to_vec();
        let spec = self.ctx.terminal(args, cwd, cols, rows)?;
        Ok((spec, format!("Install: {}", id.name())))
    }

    pub fn agent_terminal_spec(
        &self,
        folder: Option<&str>,
        cols: u16,
        rows: u16,
    ) -> Result<(PtySpec, String), JobError> {
        let cwd = self.ctx.resolve(folder, None)?;
        let spec = self.ctx.terminal(Vec::new(), cwd, cols, rows)?;
        Ok((spec, "Agent".to_string()))
    }

    pub fn wait_idle(&self) {
        self.scheduler.wait_idle();
    }
}
