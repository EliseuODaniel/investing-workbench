//! JSON-RPC `stdio` Model Context Protocol (MCP) server for Investing Workbench v2.
//!
//! Registers the curated 10 `iwb.*` tools and 6 `iwb://` resources over local `stdio`
//! without binding any network port.

pub mod protocol;
pub mod registry;
pub mod server;

pub use registry::{registered_resources, registered_tools};
pub use server::McpServer;
