use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use chrono::Utc;
use flux_telemetry_server::model::config::ServerConfig;
use flux_telemetry_server::model::rate_limit::RateLimiter;
use flux_telemetry_server::services::http::{build_router, AppState};
use flux_telemetry_server::services::storage::TelemetryStore;
use tokio::net::TcpListener;
use tokio::time;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    init_logging();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("exclude") => match run_exclude(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("exclude failed: {err}");
                ExitCode::FAILURE
            }
        },
        Some("backup") => run_backup_command(&args[1..]),
        Some("prune") => run_prune_command(&args[1..]),
        Some("--help" | "-h" | "help") => {
            print_usage();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown subcommand: {other}");
            print_usage();
            ExitCode::FAILURE
        }
        None => run_server().await,
    }
}

async fn run_server() -> ExitCode {
    let config = match ServerConfig::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("configuration error: {err}");
            return ExitCode::FAILURE;
        }
    };

    let store = match TelemetryStore::open(config.db_path()) {
        Ok(store) => Arc::new(store),
        Err(err) => {
            eprintln!("failed to open sqlite store: {err}");
            return ExitCode::FAILURE;
        }
    };

    if let Ok(report) = store.prune_expired(config.raw_ttl_days(), Utc::now().timestamp()) {
        tracing::info!(
            raw_events_deleted = report.raw_events_deleted,
            received_batches_deleted = report.received_batches_deleted,
            ttl_days = config.raw_ttl_days(),
            "startup retention sweep finished"
        );
    }

    let rate_limiter = Arc::new(RateLimiter::new(
        config.rate_limit_rps(),
        config.rate_limit_burst(),
        config.install_rpm(),
    ));

    let state = AppState {
        store: store.clone(),
        rate_limiter,
        stats_token: Arc::from(config.stats_token()),
    };

    spawn_retention_worker(store, config.raw_ttl_days(), config.retention_interval());

    let listener = match TcpListener::bind(config.bind_addr()).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("failed to bind {}: {err}", config.bind_addr());
            return ExitCode::FAILURE;
        }
    };

    tracing::info!(
        bind_addr = %config.bind_addr(),
        ttl_days = config.raw_ttl_days(),
        "flux-telemetry-server listening"
    );

    let router = build_router(state);
    if let Err(err) = axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        tracing::error!("server terminated with error: {err}");
        return ExitCode::FAILURE;
    }

    tracing::info!("flux-telemetry-server stopped cleanly");
    ExitCode::SUCCESS
}

fn spawn_retention_worker(
    store: Arc<TelemetryStore>,
    ttl_days: u32,
    interval: std::time::Duration,
) {
    tokio::spawn(async move {
        let mut ticker = time::interval(interval);
        ticker.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let store_clone = store.clone();
            let now = Utc::now().timestamp();
            match tokio::task::spawn_blocking(move || store_clone.prune_expired(ttl_days, now))
                .await
            {
                Ok(Ok(report)) => {
                    tracing::info!(
                        raw_events_deleted = report.raw_events_deleted,
                        received_batches_deleted = report.received_batches_deleted,
                        "scheduled retention sweep finished"
                    );
                }
                Ok(Err(err)) => tracing::error!("retention sweep failed: {err}"),
                Err(_) => tracing::error!("retention worker task panicked"),
            }
        }
    });
}

fn run_exclude(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let usage = "exclude --db <path> (--add <id> [--note <text>] | --remove <id> | --list)";
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let ["--db", db, action @ ..] = args.as_slice() else {
        return Err(usage.into());
    };
    let store = TelemetryStore::open(std::path::Path::new(db))?;
    match action {
        ["--list"] => {
            for (pattern, note) in store.exclusions()? {
                println!("{pattern}\t{note}")
            }
        }
        ["--add", id] => store.add_exclusion(id, "")?,
        ["--add", id, "--note", note] => store.add_exclusion(id, note)?,
        ["--remove", id] => store.remove_exclusion(id)?,
        _ => return Err(usage.into()),
    }
    Ok(())
}

fn run_backup_command(args: &[String]) -> ExitCode {
    let Some(db_path) = find_flag_value(args, "--db") else {
        eprintln!("usage: flux-telemetry-server backup --db <path> --output <path>");
        return ExitCode::FAILURE;
    };
    let Some(output_path) = find_flag_value(args, "--output") else {
        eprintln!("usage: flux-telemetry-server backup --db <path> --output <path>");
        return ExitCode::FAILURE;
    };

    let store = match TelemetryStore::open(&PathBuf::from(db_path)) {
        Ok(store) => store,
        Err(err) => {
            eprintln!("failed to open source database: {err}");
            return ExitCode::FAILURE;
        }
    };

    match store.backup_to_path(&PathBuf::from(output_path)) {
        Ok(()) => {
            println!("backup written to {output_path}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("backup failed: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_prune_command(args: &[String]) -> ExitCode {
    let Some(db_path) = find_flag_value(args, "--db") else {
        eprintln!("usage: flux-telemetry-server prune --db <path> [--ttl-days 90]");
        return ExitCode::FAILURE;
    };
    let ttl_days = match find_flag_value(args, "--ttl-days") {
        Some(raw) => match raw.parse::<u32>() {
            Ok(days) if days >= 1 => days,
            _ => {
                eprintln!("invalid --ttl-days: {raw}");
                return ExitCode::FAILURE;
            }
        },
        None => 90,
    };

    let store = match TelemetryStore::open(&PathBuf::from(db_path)) {
        Ok(store) => store,
        Err(err) => {
            eprintln!("failed to open database: {err}");
            return ExitCode::FAILURE;
        }
    };

    match store.prune_expired(ttl_days, Utc::now().timestamp()) {
        Ok(report) => {
            println!(
                "pruned raw_events={} received_batches={}",
                report.raw_events_deleted, report.received_batches_deleted
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("prune failed: {err}");
            ExitCode::FAILURE
        }
    }
}

fn find_flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].as_str())
}

fn init_logging() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("flux_telemetry_server=info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sigterm) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sigterm.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

fn print_usage() {
    println!(
        "flux-telemetry-server\n\n\
         Commands:\n  \
           (default)                                     Start HTTP server\n  \
           exclude --db <path> (--add <id> [--note <text>] | --remove <id> | --list)\n  \
           backup --db <path> --output <path>            Create online SQLite WAL backup\n  \
           prune  --db <path> [--ttl-days 90]            Delete expired raw events"
    );
}
