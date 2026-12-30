//! BootTime CLI and standalone read-only stdio MCP server entry point.

use std::io;
use std::process::ExitCode;

use boottime_cli::cli::Cli;
use boottime_cli::i18n::Lang;
use boottime_cli::render::color_enabled;
use boottime_cli::{run_cli, run_mcp_stdio, AppContext};
use boottime_core::privacy::PrivacyContext;
use boottime_storage::{default_db_path, HistoryStore};
use boottime_win::WindowsHost;
use clap::Parser;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let db_path = cli.db.clone().unwrap_or_else(default_db_path);

    let store = match HistoryStore::open(&db_path) {
        Ok(s) => s,
        Err(err) => {
            eprintln!(
                "boottime: failed to open history database at {}: {err}",
                db_path.display()
            );
            return ExitCode::FAILURE;
        }
    };

    let host = WindowsHost::new();
    let lang_override = cli.lang.map(Lang::from);
    let ctx = AppContext {
        telemetry: &host,
        startup: &host,
        acl: &host,
        integration: &host,
        updater: &host,
        store: &store,
        privacy: PrivacyContext::from_env(),
        use_color: !cli.mcp && color_enabled(),
        lang_override,
    };

    let result = if cli.mcp {
        run_mcp_stdio(&ctx)
    } else {
        let stdout = io::stdout();
        let mut handle = stdout.lock();
        run_cli(cli, &ctx, &mut handle)
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("boottime: {err}");
            ExitCode::FAILURE
        }
    }
}
