use std::net::SocketAddr;

use clap::Parser;
use tracing_subscriber::EnvFilter;

use iwb_data::Database;
use iwb_mcp::McpServer;
use iwb_server::cli::{Cli, Commands, DatasetAction};
use iwb_server::market_data::scan_local_parquet_files;
use iwb_server::middleware::is_loopback_host;
use iwb_server::openapi::openapi_document;
use iwb_server::routes::backtest::{execute_backtest_sync, BacktestRequestBody};
use iwb_server::routes::investments::{compare_investments, CompareRequestBody};
use iwb_server::state::AppState;

fn open_browser_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Always write logs to stderr so `iwb mcp` stdio JSON-RPC stream stays clean.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Serve {
            host,
            port,
            allow_non_loopback,
            open,
        } => {
            if !allow_non_loopback && !is_loopback_host(&host) {
                return Err(format!(
                    "refusing to bind non-loopback host '{host}' without --allow-non-loopback"
                )
                .into());
            }

            let db = Database::open_file(&cli.db_path)?;
            let state = AppState::new(db, host.clone(), allow_non_loopback);
            let app = iwb_server::build_app(state);
            let addr: SocketAddr = format!("{host}:{port}").parse()?;

            tracing::info!(%addr, "starting Investing Workbench v2 server");
            let listener = tokio::net::TcpListener::bind(addr).await?;
            if open {
                let url = format!("http://{host}:{port}");
                open_browser_url(&url);
            }
            axum::serve(listener, app).await?;
        }
        Commands::Mcp => {
            let db = Database::open_file(&cli.db_path)?;
            let server = McpServer::new(db, env!("CARGO_PKG_VERSION"));
            server.run_stdio()?;
        }
        Commands::Status { json } => {
            let db = Database::open_file(&cli.db_path)?;
            let counts = db.summary_counts()?;
            let schema_version = db.schema_version()?;
            let cwd = std::env::current_dir().unwrap_or_default();
            let local_datasets = scan_local_parquet_files(&cwd).len() as u64;
            let datasets_total = counts.datasets.max(local_datasets);
            if json {
                let payload = serde_json::json!({
                    "service": "investing-workbench",
                    "version": env!("CARGO_PKG_VERSION"),
                    "runtime": "rust",
                    "schema_version": schema_version,
                    "runs_count": counts.runs,
                    "jobs_count": counts.jobs,
                    "datasets_count": datasets_total,
                });
                println!("{}", serde_json::to_string_pretty(&payload)?);
            } else {
                println!(
                    "Investing Workbench v{} (rust) | schema v{} | runs={} jobs={} datasets={}",
                    env!("CARGO_PKG_VERSION"),
                    schema_version,
                    counts.runs,
                    counts.jobs,
                    datasets_total
                );
            }
        }
        Commands::Openapi { output } => {
            let spec = serde_json::to_string_pretty(&openapi_document())?;
            if let Some(path) = output {
                if let Some(parent) = path.parent() {
                    if !parent.as_os_str().is_empty() {
                        std::fs::create_dir_all(parent)?;
                    }
                }
                std::fs::write(&path, spec)?;
                tracing::info!(path = %path.display(), "wrote OpenAPI specification");
            } else {
                println!("{spec}");
            }
        }
        Commands::Compare {
            assets,
            start_date,
            initial_capital,
            monthly_contribution,
        } => {
            let db = Database::open_file(&cli.db_path)?;
            let state = AppState::new(db, "127.0.0.1".into(), false);
            let req = CompareRequestBody {
                asset_ids: assets,
                start_date,
                end_date: None,
                initial_capital: Some(initial_capital),
                monthly_contribution: Some(monthly_contribution),
                benchmark_ids: vec!["selic_cash".into()],
                decision_profile: None,
            };
            let axum::Json(result) = compare_investments(axum::extract::State(state), axum::Json(req)).await;
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
        Commands::Backtest { config, strategies } => {
            let db = Database::open_file(&cli.db_path)?;
            let state = AppState::new(db, "127.0.0.1".into(), false);
            let body = BacktestRequestBody {
                config_path: Some(config.display().to_string()),
                strategies,
                initial_capital: Some(10_000.0),
                fee_rate: Some(0.001),
                slippage: Some(0.0005),
                ..Default::default()
            };
            let result = execute_backtest_sync(&state, &body);
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
        Commands::Datasets { action, id } => {
            let db = Database::open_file(&cli.db_path)?;
            let cwd = std::env::current_dir().unwrap_or_default();
            let payload = match action {
                DatasetAction::List => {
                    let db_items = db.datasets().list().unwrap_or_default();
                    let local = scan_local_parquet_files(&cwd);
                    serde_json::json!({
                        "action": "list",
                        "db_datasets_count": db_items.len(),
                        "local_parquet_count": local.len(),
                        "local_datasets": local.into_iter().map(|(name, path, rows)| serde_json::json!({
                            "dataset_id": name,
                            "file_path": path,
                            "row_count": rows,
                        })).collect::<Vec<_>>(),
                    })
                }
                DatasetAction::Inspect => {
                    let dataset_id = id.unwrap_or_default();
                    if let Ok(Some(rec)) = db.datasets().get(&dataset_id) {
                        serde_json::to_value(rec)?
                    } else {
                        serde_json::json!({
                            "action": "inspect",
                            "dataset_id": dataset_id,
                            "status": "not_found_in_db"
                        })
                    }
                }
            };
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
    }

    Ok(())
}
