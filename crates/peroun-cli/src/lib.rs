//! Runs the agent command-line tool's plugin and MCP subcommands as argument lists.
pub mod command;
pub mod marketplaces;
pub mod mcp;
pub mod mcp_spec;
pub mod plugins;
pub mod run;
pub mod text;

pub use marketplaces::{Marketplace, SourceKind, parse_marketplace_list, source_kind};
pub use plugins::{
    AvailablePlugin, Component, ComponentKind, ContextCost, ParseError, Plugin, PluginDetails,
    PluginList, PluginScope, parse_plugin_details, parse_plugin_list,
};
