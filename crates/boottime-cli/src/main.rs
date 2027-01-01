//! BootTime CLI and standalone read-only stdio MCP server entry point.

use std::io;
use std::path::Path;
use std::process::ExitCode;

use boottime_app::{AppPaths, BootTimeApp};
use boottime_cli::cli::Cli;
use boottime_cli::i18n::Lang;
use boottime_cli::render::color_enabled;
use boottime_cli::{resolve_gui_exe_for_cli, run_cli, run_mcp_stdio, AppContext};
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

    let current_exe = std::env::current_exe().ok();
    let exe_dir = current_exe
        .as_deref()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let exe_path = current_exe
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "boottime.exe".to_string());

    let app = BootTimeApp::new(
        WindowsHost::new(),
        store,
        AppPaths {
            db_path: db_path.to_string_lossy().into_owned(),
            exe_path,
            gui_exe_path: Some(resolve_gui_exe_for_cli()),
            exe_dir,
            icon_png_path: None,
            embedded_icon_png: None,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
        },
    );

    let lang_override = cli.lang.map(Lang::from);
    let ctx = AppContext {
        app: &app,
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
