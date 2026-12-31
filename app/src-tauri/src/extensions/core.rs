use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

use peroun_cli::command::{Access, CliCommand, Name, PluginId, Scope, Source};
use peroun_cli::mcp::{redact_args, redact_detail};
use peroun_cli::run::{Output, RunError, RunSpec, spec_for};
use peroun_pty::PtySpec;
use serde_json::Value;

use super::consent::ConsentRequest;
use super::errors::JobError;
use super::folders;
use super::health::{self, Schedule};
use super::jobs::{ChangedWhat, ExtEvent, Job, JobKind, Scheduler};
use super::mcp::{self, McpAddRequest};
use super::plugins;
use super::settings::{HealthCommand, HealthSettings, NotSaved, Settings};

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
pub type PickProgram = Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>;
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;
pub type OpenSessions = Arc<dyn Fn() -> Vec<(String, PathBuf)> + Send + Sync>;

pub struct CoreConfig {
    pub program: Option<PathBuf>,
    pub home: PathBuf,
    pub env_extra: Vec<(String, String)>,
    pub runner: Arc<dyn Runner>,
    pub consent: Arc<dyn Consent>,
    pub known: KnownFolders,
    pub emit: Arc<dyn Fn(ExtEvent) + Send + Sync>,
    pub secrets: Arc<dyn peroun_secrets::SecretStore + Send + Sync>,
    /// The helper copy whose path the agent's configuration keeps.
    pub mcp_helper: PathBuf,
    pub settings_file: PathBuf,
    pub pick_program: PickProgram,
    /// Milliseconds since the epoch.
    pub clock: Clock,
    /// Open agent sessions: key and folder.
    pub sessions: OpenSessions,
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
    pub secrets: Arc<dyn peroun_secrets::SecretStore + Send + Sync>,
    helper: Mutex<Helper>,
    pub settings: Settings,
    pub clock: Clock,
}

/// Installs the helper copy and returns its path, or a short reason it could not.
pub type InstallHelper = Arc<dyn Fn() -> Result<PathBuf, String> + Send + Sync>;

struct Helper {
    path: PathBuf,
    install: Option<InstallHelper>,
}

impl Ctx {
    pub fn env_extra(&self) -> &[(String, String)] {
        &self.env_extra
    }

    /// The helper's path, installing it again when an earlier try failed.
    pub fn mcp_helper(&self) -> Result<PathBuf, JobError> {
        let mut helper = lock(&self.helper);
        if helper.path.is_absolute() {
            return Ok(helper.path.clone());
        }
        let failed = |message: String| JobError::new(super::errors::ErrorCode::Failed, message);
        let Some(install) = helper.install.clone() else {
            return Err(failed(
                "Peroun's helper for saved values is not available".to_string(),
            ));
        };
        match install() {
            Ok(path) if path.is_absolute() => {
                helper.path.clone_from(&path);
                Ok(path)
            }
            Ok(_) => Err(failed(
                "Peroun could not install its helper for saved values".to_string(),
            )),
            Err(reason) => Err(failed(format!(
                "Peroun could not install its helper for saved values: {}",
                peroun_cli::text::clean_line(&redact_detail(&reason), 160)
            ))),
        }
    }

    pub fn runner(&self) -> &dyn Runner {
        self.runner.as_ref()
    }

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
        let fixed: Vec<String> = spec.env_set.iter().map(|(k, _)| k.clone()).collect();
        let extra = self
            .env_extra
            .iter()
            .filter(|(k, _)| !fixed.iter().any(|f| f.eq_ignore_ascii_case(k)));
        spec.env_set.extend(extra.cloned());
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
    listing: Running,
    checking: Running,
    schedule: Mutex<Schedule>,
    pick_program: PickProgram,
    sessions: OpenSessions,
    login_help: Mutex<Option<LoginHelp>>,
    logins: Mutex<HashMap<(String, Option<PathBuf>), mcp::LoginOpened>>,
}

/// What the agent's `mcp --help` said, for the program as it was then.
struct LoginHelp {
    program: PathBuf,
    modified: Option<SystemTime>,
    login: bool,
}

const PLUGINS_CHANGED: &[ChangedWhat] = &[ChangedWhat::Plugins];
const MARKETPLACES_CHANGED: &[ChangedWhat] = &[ChangedWhat::Marketplaces, ChangedWhat::Plugins];
const MCP_CHANGED: &[ChangedWhat] = &[ChangedWhat::Mcp];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

type Running = Arc<Mutex<HashMap<PathBuf, String>>>;

/// Forgets a running job when it ends, however it ends.
struct Listed {
    running: Running,
    key: PathBuf,
    id: String,
}

impl Drop for Listed {
    fn drop(&mut self) {
        let mut running = lock(&self.running);
        if running.get(&self.key) == Some(&self.id) {
            running.remove(&self.key);
        }
    }
}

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
            secrets,
            mcp_helper,
            settings_file,
            pick_program,
            clock,
            sessions,
        } = config;
        // Timed checks count from the core's start.
        let started = clock();
        ExtensionsCore {
            ctx: Arc::new(Ctx {
                program,
                home,
                env_extra,
                runner,
                consent,
                known,
                secrets,
                helper: Mutex::new(Helper {
                    path: mcp_helper,
                    install: None,
                }),
                settings: Settings::open(settings_file),
                clock,
            }),
            scheduler: Scheduler::new(emit),
            next: AtomicU64::new(0),
            listing: Arc::default(),
            checking: Arc::default(),
            schedule: Mutex::new(Schedule {
                watched: None,
                last_ms: started,
                seq: 0,
            }),
            pick_program,
            sessions,
            login_help: Mutex::new(None),
            logins: Mutex::default(),
        }
    }

    /// Lets an add that saves values retry a helper install that failed.
    #[must_use]
    pub fn with_helper_install(self, install: InstallHelper) -> ExtensionsCore {
        lock(&self.ctx.helper).install = Some(install);
        self
    }

    fn next_id(&self) -> String {
        format!("job-{}", self.next.fetch_add(1, Ordering::Relaxed) + 1)
    }

    fn submit(
        &self,
        kind: JobKind,
        access: Access,
        changes: &'static [ChangedWhat],
        work: impl FnOnce(&Ctx) -> Result<Value, JobError> + Send + 'static,
    ) -> Result<String, JobError> {
        self.submit_as(self.next_id(), kind, access, changes, work)
    }

    fn submit_as(
        &self,
        id: String,
        kind: JobKind,
        access: Access,
        changes: &'static [ChangedWhat],
        work: impl FnOnce(&Ctx) -> Result<Value, JobError> + Send + 'static,
    ) -> Result<String, JobError> {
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

    /// The Plugins view's listing, run on the calling thread without a job.
    pub fn plugin_list_now(
        &self,
        cwd: &Path,
        folder: Option<&Path>,
    ) -> Result<peroun_cli::PluginList, JobError> {
        plugins::list(&self.ctx, false, cwd, folder)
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

    /// The install terminal, opened only after the user agrees in the core's own dialog.
    pub fn install_terminal(
        &self,
        id: &str,
        scope: Scope,
        folder: Option<&str>,
        cols: u16,
        rows: u16,
    ) -> Result<(PtySpec, String), JobError> {
        let opened = self.install_terminal_spec(id, scope, folder, cols, rows)?;
        let request = ConsentRequest::InstallPlugin {
            id: PluginId::parse(id)?.as_str().to_string(),
            scope,
        };
        if !self.ctx.consent.confirm(&request) {
            return Err(JobError::declined());
        }
        Ok(opened)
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

fn not_saved(why: NotSaved) -> JobError {
    JobError::new(
        super::errors::ErrorCode::Failed,
        why.message_or("Could not save Peroun's settings"),
    )
}

impl ExtensionsCore {
    /// One job per folder in `running` at a time: a call while one is queued or running gets its
    /// job id. The lock is not held across submit, so a job that ends at once can clear its entry.
    fn coalesced(
        &self,
        running: &Running,
        cwd: PathBuf,
        kind: JobKind,
        work: impl FnOnce(&Ctx, &Path) -> Result<Value, JobError> + Send + 'static,
    ) -> Result<String, JobError> {
        let id = {
            let mut map = lock(running);
            if let Some(id) = map.get(&cwd) {
                return Ok(id.clone());
            }
            let id = self.next_id();
            map.insert(cwd.clone(), id.clone());
            id
        };
        let guard = Listed {
            running: Arc::clone(running),
            key: cwd.clone(),
            id: id.clone(),
        };
        self.submit_as(id, kind, Access::Read, &[], move |ctx| {
            let _guard = guard;
            work(ctx, &cwd)
        })
    }

    pub fn mcp_list(&self, folder: Option<&str>) -> Result<String, JobError> {
        let cwd = self.ctx.resolve(folder, None)?;
        self.coalesced(&self.listing, cwd, JobKind::McpList, mcp::list)
    }

    pub fn mcp_get(&self, name: &str, folder: Option<&str>) -> Result<String, JobError> {
        let name = Name::parse(name)?;
        let cwd = self.ctx.resolve(folder, None)?;
        self.submit(JobKind::McpGet, Access::Read, &[], move |ctx| {
            mcp::get(ctx, name, &cwd)
        })
    }

    pub fn mcp_add(&self, req: McpAddRequest) -> Result<String, JobError> {
        let plan = mcp::plan_add(&self.ctx, req)?;
        self.submit(JobKind::McpAdd, Access::Write, MCP_CHANGED, move |ctx| {
            mcp::add(ctx, plan)
        })
    }

    /// `in_keychain` is what the details showed; the record alone decides what is deleted. With
    /// no scope (a list row without one) the agent chooses, or refuses when several have it.
    pub fn mcp_remove(
        &self,
        name: &str,
        scope: impl Into<Option<Scope>>,
        folder: Option<&str>,
        in_keychain: bool,
    ) -> Result<String, JobError> {
        let scope = scope.into();
        let name = Name::parse(name)?;
        let cwd = self.ctx.resolve(folder, scope)?;
        self.submit(JobKind::McpRemove, Access::Write, MCP_CHANGED, move |ctx| {
            mcp::remove(ctx, name, scope, &cwd, in_keychain)
        })
    }

    pub fn login_spec(
        &self,
        name: &str,
        folder: Option<&str>,
        cols: u16,
        rows: u16,
        agent: bool,
    ) -> Result<mcp::LoginTerminal, JobError> {
        let name = Name::parse(name)?;
        let cwd = self.ctx.resolve(folder, None)?;
        let title = format!("Sign in: {}", name.as_str());
        if !agent && !mcp::is_plugin_server(&name) && self.agent_has_login(&cwd)? {
            let args = ["mcp", "login", name.as_str()].map(str::to_string).to_vec();
            return Ok(mcp::LoginTerminal {
                spec: self.ctx.terminal(args, cwd, cols, rows)?,
                title,
                hint: None,
                via: mcp::LoginVia::Login,
            });
        }
        Ok(mcp::LoginTerminal {
            spec: self.ctx.terminal(Vec::new(), cwd, cols, rows)?,
            title,
            hint: Some(mcp::agent_hint(&name)),
            via: mcp::LoginVia::Agent,
        })
    }

    /// Opens the server's sign-in tab, or answers its live one again: one per server name and
    /// folder, while `live` says its program runs.
    #[allow(clippy::too_many_arguments)]
    pub fn open_login(
        &self,
        name: &str,
        folder: Option<&str>,
        cols: u16,
        rows: u16,
        agent: bool,
        open: &dyn Fn(PtySpec, String) -> Result<String, JobError>,
        live: &dyn Fn(&str) -> bool,
    ) -> Result<mcp::LoginOpened, JobError> {
        let key = (
            Name::parse(name)?.as_str().to_string(),
            self.ctx.resolve(folder, None).ok(),
        );
        let mut logins = lock(&self.logins);
        logins.retain(|_, opened| live(&opened.pty_id));
        if let Some(opened) = logins.get(&key) {
            return Ok(opened.clone());
        }
        let login = self.login_spec(name, folder, cols, rows, agent)?;
        let opened = mcp::LoginOpened {
            pty_id: open(login.spec, login.title)?,
            hint: login.hint,
            via: login.via,
        };
        logins.insert(key, opened.clone());
        Ok(opened)
    }

    /// Asked once per program and modification time; a help that fails is not kept.
    fn agent_has_login(&self, cwd: &Path) -> Result<bool, JobError> {
        let program = self.ctx.program()?.to_path_buf();
        let modified = std::fs::metadata(&program).and_then(|m| m.modified()).ok();
        let mut seen = lock(&self.login_help);
        if let Some(help) = seen.as_ref()
            && help.program == program
            && help.modified == modified
        {
            return Ok(help.login);
        }
        let spec = mcp::help_spec(&self.ctx, cwd)?;
        let Ok(out) = self.ctx.runner().run(&spec) else {
            return Ok(false);
        };
        if !out.success() {
            return Ok(false);
        }
        let login = mcp::lists_login(&String::from_utf8_lossy(&out.stdout));
        *seen = Some(LoginHelp {
            program,
            modified,
            login,
        });
        Ok(login)
    }

    pub fn sessions_in_folder(&self, folder: &str) -> Result<Vec<String>, JobError> {
        let target = self.ctx.resolve(Some(folder), None)?;
        Ok((self.sessions)()
            .into_iter()
            .filter(|(_, path)| folders::canonical(path).as_ref() == Some(&target))
            .map(|(key, _)| key)
            .collect())
    }
}

impl ExtensionsCore {
    pub fn health_settings(&self) -> HealthSettings {
        self.ctx.settings.read(|s| s.health())
    }

    pub fn health_set_interval(&self, minutes: u32) -> Result<(), JobError> {
        if !health::INTERVALS.contains(&minutes) {
            return Err(JobError::invalid("not a supported interval"));
        }
        self.ctx
            .settings
            .update(|s| s.set_interval(minutes))
            .map_err(not_saved)
    }

    pub fn health_watch(&self, on: bool, folder: Option<&str>) -> Result<(), JobError> {
        self.health_watch_seq(on, folder, None)
    }

    /// With `seq`, a call numbered at or below one already applied is ignored, since calls can
    /// arrive out of order.
    pub fn health_watch_seq(
        &self,
        on: bool,
        folder: Option<&str>,
        seq: Option<u64>,
    ) -> Result<(), JobError> {
        let watched = if on {
            self.ctx.resolve(folder, None)?;
            Some(folder.map(str::to_string))
        } else {
            None
        };
        let mut schedule = lock(&self.schedule);
        if let Some(seq) = seq {
            if seq <= schedule.seq {
                return Ok(());
            }
            schedule.seq = seq;
        }
        schedule.watched = watched;
        Ok(())
    }

    /// Opens the program dialog, then asks before keeping the command; `None` when either
    /// is cancelled.
    pub fn health_pick(&self, server: &str) -> Result<Option<HealthCommand>, JobError> {
        Name::parse(server)?;
        let Some(path) = (self.pick_program)() else {
            return Ok(None);
        };
        let program = path
            .to_str()
            .filter(|_| path.is_absolute())
            .ok_or_else(|| JobError::invalid("Peroun cannot use a program at this path"))?
            .to_string();
        let args = self
            .health_settings()
            .commands
            .get(server)
            .map(|c| c.args.clone());
        let command = HealthCommand {
            program,
            args: args.unwrap_or_default(),
        };
        if !self.ask_health(server, &command) {
            return Ok(None);
        }
        self.save_health(server, command.clone())?;
        Ok(Some(command))
    }

    pub fn health_set_args(&self, server: &str, args: Vec<String>) -> Result<(), JobError> {
        Name::parse(server)?;
        health::check_args(&args)?;
        let program = self
            .health_settings()
            .commands
            .get(server)
            .map(|c| c.program.clone())
            .ok_or_else(|| JobError::invalid("Choose a program first"))?;
        let command = HealthCommand { program, args };
        if !self.ask_health(server, &command) {
            return Err(JobError::declined());
        }
        self.save_health(server, command)
    }

    pub fn health_remove(&self, server: &str) -> Result<(), JobError> {
        self.ctx
            .settings
            .update(|s| s.commands_mut().remove(server))
            .map(|_| ())
            .map_err(not_saved)
    }

    /// The dialog shows the arguments redacted and says when one looks like a secret.
    fn ask_health(&self, server: &str, command: &HealthCommand) -> bool {
        self.ctx.consent.confirm(&ConsentRequest::HealthCommand {
            server: server.to_string(),
            program: command.program.clone(),
            args: redact_args(&command.args),
        })
    }

    fn save_health(&self, server: &str, command: HealthCommand) -> Result<(), JobError> {
        self.ctx
            .settings
            .update(|s| s.commands_mut().insert(server.to_string(), command))
            .map(|_| ())
            .map_err(not_saved)
    }

    /// Coalesced per folder like [`ExtensionsCore::mcp_list`], so a slow run never piles up.
    pub fn health_run(&self, folder: Option<&str>) -> Result<String, JobError> {
        let cwd = self.ctx.resolve(folder, None)?;
        self.coalesced(&self.checking, cwd, JobKind::HealthRun, |ctx, cwd| {
            Ok(serde_json::to_value(health::run(ctx, cwd)).unwrap_or(Value::Null))
        })
    }

    /// The timer's step. Checks run only while a folder is watched and the user turned the
    /// interval on, since a check starts every configured local server.
    pub fn tick(&self) {
        let settings = self.health_settings();
        let due = lock(&self.schedule).due(settings.interval_minutes, (self.ctx.clock)());
        let Some(folder) = due else { return };
        let _ = self.mcp_list(folder.as_deref());
        if !settings.commands.is_empty() {
            let _ = self.health_run(folder.as_deref());
        }
    }
}
