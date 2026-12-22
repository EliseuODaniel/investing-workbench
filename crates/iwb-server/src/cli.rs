use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

/// Investing Workbench v2 unified Rust binary (`iwb`).
#[derive(Debug, Parser)]
#[command(name = "iwb", version, about = "Investing Workbench v2 CLI and server")]
pub struct Cli {
    /// Path to the local SQLite database file.
    #[arg(long, global = true, env = "IWB_DB_PATH", default_value = "data/iwb.sqlite3")]
    pub db_path: PathBuf,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Start the HTTP API and embedded SPA web server.
    Serve {
        /// Bind address (loopback-first by default).
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        /// TCP port to listen on.
        #[arg(long, default_value_t = 8774)]
        port: u16,
        /// Explicitly allow non-loopback bind/Host headers.
        #[arg(long, default_value_t = false)]
        allow_non_loopback: bool,
        /// Open the web UI automatically in the default browser after startup.
        #[arg(long, default_value_t = false)]
        open: bool,
    },
    /// Run the JSON-RPC MCP server over local stdio.
    Mcp,
    /// Print system readiness and local catalog/run counts.
    Status {
        /// Emit machine-readable JSON output.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Emit the generated OpenAPI 3.1 specification.
    Openapi {
        /// Optional file path to write the JSON specification to (defaults to stdout).
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Compare equal cash flows across investment alternatives.
    Compare {
        /// Asset IDs to compare (comma-separated or repeated).
        #[arg(long, value_delimiter = ',')]
        assets: Vec<String>,
        /// ISO start date (YYYY-MM-DD).
        #[arg(long)]
        start_date: Option<String>,
        /// Initial capital amount.
        #[arg(long, default_value_t = 10_000.0)]
        initial_capital: f64,
        /// Monthly recurring contribution.
        #[arg(long, default_value_t = 500.0)]
        monthly_contribution: f64,
    },
    /// Execute or submit a backtest run from a repository config.
    Backtest {
        /// Path to YAML config under configs/.
        #[arg(long)]
        config: PathBuf,
        /// Strategy names to execute.
        #[arg(long, value_delimiter = ',')]
        strategies: Vec<String>,
    },
    /// Inspect or list local catalogued datasets.
    Datasets {
        #[arg(long, value_enum, default_value_t = DatasetAction::List)]
        action: DatasetAction,
        /// Dataset identifier (required for `inspect`).
        #[arg(long)]
        id: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DatasetAction {
    List,
    Inspect,
}
