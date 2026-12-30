//! Plugin, marketplace and MCP server management through the agent's command-line tool, run as
//! jobs.

pub(crate) mod commands;
mod consent;
mod core;
mod errors;
mod folders;
mod health;
mod jobs;
mod mcp;
mod plugins;
mod settings;

pub(crate) use self::consent::record_main_thread;
pub use self::consent::{ConsentRequest, DialogConsent, consent_text, consent_text_saving};
pub use self::core::{
    CliRunner, Clock, Consent, CoreConfig, ExtensionsCore, InstallHelper, KnownFolders,
    MarketplaceAction, MarketplaceActionRequest, OpenSessions, PickProgram, PluginAction,
    PluginActionRequest, Runner,
};
pub use self::errors::{ErrorCode, JobError, needs_terminal};
pub use self::health::HealthResult;
pub use self::jobs::{Changed, ChangedWhat, ExtEvent, JobEvent, JobKind, JobState};
pub use self::mcp::{
    LoginOpened, LoginTerminal, LoginVia, McpAddRequest, McpAddServer, SecretPair,
};
pub use self::settings::{HealthCommand, HealthSettings, KeychainRecord};
