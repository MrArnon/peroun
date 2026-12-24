//! Plugin and marketplace management through the agent's command-line tool, run as jobs.

pub(crate) mod commands;
mod consent;
mod core;
mod errors;
mod folders;
mod jobs;
mod plugins;

pub use self::consent::{ConsentRequest, DialogConsent, consent_text, consent_text_saving};
pub use self::core::{
    CliRunner, Consent, CoreConfig, ExtensionsCore, KnownFolders, MarketplaceAction,
    MarketplaceActionRequest, PluginAction, PluginActionRequest, Runner,
};
pub use self::errors::{ErrorCode, JobError, needs_terminal};
pub use self::jobs::{Changed, ChangedWhat, ExtEvent, JobEvent, JobKind, JobState};
