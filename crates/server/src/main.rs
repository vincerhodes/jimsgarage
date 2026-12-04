use std::{env, fs, path::Path};

use anyhow::{bail, Context};
use axum::Router;
use tracing_subscriber::EnvFilter;

#[derive(Clone, Copy)]
enum SelectedApp {
    Crema,
    Pantry,
    Wesplit,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("warn,jimsgarage_apps=info")),
        )
        .init();

    for variable in ["CREMA_ENV_FILE", "PANTRY_ENV_FILE", "WESPLIT_ENV_FILE"] {
        load_env_file(variable)?;
    }

    match selected_app()? {
        Some(SelectedApp::Crema) => serve_crema().await,
        Some(SelectedApp::Pantry) => serve_pantry().await,
        Some(SelectedApp::Wesplit) => serve_wesplit().await,
        None => {
            tokio::try_join!(serve_crema(), serve_pantry(), serve_wesplit())?;
            Ok(())
        }
    }
}

fn selected_app() -> anyhow::Result<Option<SelectedApp>> {
    let mut args = env::args().skip(1);
    let Some(argument) = args.next() else {
        return Ok(None);
    };
    if argument != "--only" {
        bail!("unknown argument: {argument}; expected --only crema|pantry|wesplit");
    }
    let Some(app) = args.next() else {
        bail!("--only requires crema, pantry, or wesplit");
    };
    if args.next().is_some() {
        bail!("too many arguments");
    }
    match app.as_str() {
        "crema" => Ok(Some(SelectedApp::Crema)),
        "pantry" => Ok(Some(SelectedApp::Pantry)),
        "wesplit" => Ok(Some(SelectedApp::Wesplit)),
        _ => bail!("invalid --only value: {app}; expected crema, pantry, or wesplit"),
    }
}

fn load_env_file(path_variable: &str) -> anyhow::Result<()> {
    let Ok(path) = env::var(path_variable) else {
        return Ok(());
    };
    let contents = fs::read_to_string(Path::new(&path))
        .with_context(|| format!("failed to read {path_variable}={path}"))?;
    for (index, line) in contents.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            bail!("invalid env entry in {path} at line {}", index + 1);
        };
        let key = key.trim();
        if key.is_empty() {
            bail!("empty env key in {path} at line {}", index + 1);
        }
        if env::var_os(key).is_some() {
            continue;
        }
        let value = value.trim();
        let value = if value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')))
        {
            &value[1..value.len() - 1]
        } else {
            value
        };
        env::set_var(key, value);
    }
    Ok(())
}

fn port(variable: &str, default: u16) -> anyhow::Result<u16> {
    match env::var(variable) {
        Ok(value) => value
            .parse()
            .with_context(|| format!("invalid port in {variable}")),
        Err(env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(error).with_context(|| format!("invalid value in {variable}")),
    }
}

fn optional_env(variable: &str) -> Option<String> {
    env::var(variable).ok().filter(|value| !value.is_empty())
}

fn env_or_default(variable: &str, default: &str) -> String {
    optional_env(variable).unwrap_or_else(|| default.to_owned())
}

async fn serve_crema() -> anyhow::Result<()> {
    let port = port("CREMA_PORT", 3007)?;
    let config = crema::AppConfig {
        db_path: env_or_default("CREMA_DB_PATH", "/app/data/crema/crema.db"),
        password: optional_env("CREMA_PASSWORD"),
    };
    serve(port, crema::router(config)?).await
}

async fn serve_pantry() -> anyhow::Result<()> {
    let port = port("PANTRY_PORT", 3006)?;
    let config = pantry::AppConfig {
        db_path: env_or_default("PANTRY_DB_PATH", "/app/data/pantry/pantry.db"),
        openrouter_api_key: optional_env("OPENROUTER_API_KEY"),
        openrouter_model: optional_env("OPENROUTER_MODEL"),
    };
    serve(port, pantry::router(config)?).await
}

async fn serve_wesplit() -> anyhow::Result<()> {
    let port = port("WESPLIT_PORT", 3005)?;
    let config = wesplit::AppConfig {
        db_path: env_or_default("WESPLIT_DB_PATH", "/app/data/wesplit/wesplit.db"),
        password: optional_env("WESPLIT_PASSWORD"),
        session_secret: optional_env("WESPLIT_SESSION_SECRET"),
    };
    serve(port, wesplit::router(config)?).await
}

async fn serve(port: u16, router: Router) -> anyhow::Result<()> {
    let address = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .with_context(|| format!("failed to bind {address}"))?;
    tracing::info!(%address, "listening");
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("HTTP server failed")
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to listen for SIGINT");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => tracing::error!(%error, "failed to listen for SIGTERM"),
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
