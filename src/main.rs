use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    process::Stdio,
    sync::Arc,
    time::Duration,
};

use anyhow::{bail, Context, Result};
use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use clap::Parser;
use serde::Deserialize;
use tracing::{error, info};

#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Args {
    /// Port to listen on
    #[arg(long, default_value_t = 3000)]
    port: u16,

    /// Address to bind to (e.g. 127.0.0.1)
    #[arg(long, default_value = "127.0.0.1")]
    address: IpAddr,

    /// Path to YAML configuration file
    #[arg(long, default_value = "post2exec.yaml")]
    config: PathBuf,
}

#[derive(Debug, Deserialize)]
struct ConfigFile {
    commands: Vec<ConfiguredCommand>,
}

#[derive(Debug, Clone, Deserialize)]
struct ConfiguredCommand {
    name: String,
    command: String,
    #[serde(default)]
    args: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ExecuteRequest {
    command: String,
    #[serde(default)]
    extra_args: Vec<String>,
    #[serde(default)]
    wait_in_seconds: u64,
}

#[derive(Clone)]
struct AppState {
    commands: Arc<HashMap<String, ConfiguredCommand>>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let args = Args::parse();
    let state = AppState {
        commands: Arc::new(load_config(&args.config)?),
    };

    let addr = SocketAddr::new(args.address, args.port);
    let app = Router::new()
        .route("/execute", post(execute))
        .with_state(state);

    info!(%addr, config=?args.config, "listening");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("bind {addr}"))?;

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;

    Ok(())
}

async fn shutdown_signal() {
    if let Err(e) = tokio::signal::ctrl_c().await {
        error!(error = %e, "failed to install Ctrl+C handler");
    }
}

fn load_config(path: &PathBuf) -> Result<HashMap<String, ConfiguredCommand>> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("read config file {}", path.display()))?;
    let parsed: ConfigFile = serde_yaml::from_str(&raw).context("parse YAML config")?;

    let mut commands = HashMap::new();
    for item in parsed.commands {
        if commands.contains_key(&item.name) {
            bail!("duplicate command name in config: {}", item.name);
        }
        commands.insert(item.name.clone(), item);
    }
    Ok(commands)
}

async fn execute(
    State(state): State<AppState>,
    Json(req): Json<ExecuteRequest>,
) -> Result<StatusCode, StatusCode> {
    let spec = state
        .commands
        .get(&req.command)
        .ok_or(StatusCode::NOT_FOUND)?;
    execute_with_timeout(spec, &req.extra_args, req.wait_in_seconds)
        .await
        .map_err(|e| {
            error!(error = %e, command = %req.command, "failed to execute command");
            StatusCode::INTERNAL_SERVER_ERROR
        })
}

async fn execute_with_timeout(
    spec: &ConfiguredCommand,
    extra_args: &[String],
    wait_seconds: u64,
) -> Result<StatusCode> {
    let mut cmd = build_command(spec);
    cmd.args(&spec.args)
        .args(extra_args)
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let mut child = cmd
        .spawn()
        .with_context(|| format!("spawn {}", spec.name))?;

    if wait_seconds == 0 {
        info!(command = %spec.name, "wait_seconds is 0, not waiting for command");
        return Ok(StatusCode::NO_CONTENT);
    }

    let timeout = Duration::from_secs(wait_seconds);

    match tokio::time::timeout(timeout, child.wait()).await {
        Ok(Ok(status)) => {
            info!(command = %spec.name, exit_code = ?status.code(), "command completed");
            Ok(StatusCode::NO_CONTENT)
        }
        Ok(Err(e)) => {
            bail!("failed to wait for command: {}", e);
        }
        Err(_) => {
            info!(command = %spec.name, wait_seconds, "command timeout, killing process");
            let _ = child.kill().await;
            Ok(StatusCode::GATEWAY_TIMEOUT)
        }
    }
}

fn build_command(spec: &ConfiguredCommand) -> tokio::process::Command {
    #[cfg(windows)]
    {
        if spec.command.eq_ignore_ascii_case("start") {
            // `start` is a cmd.exe builtin.
            let mut c = tokio::process::Command::new("cmd");
            c.arg("/C").arg("start").arg("");
            c
        } else {
            tokio::process::Command::new(&spec.command)
        }
    }

    #[cfg(not(windows))]
    tokio::process::Command::new(&spec.command)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn unknown_command_returns_404() {
        let state = AppState {
            commands: Arc::new(HashMap::new()),
        };
        let app = Router::new()
            .route("/execute", post(execute))
            .with_state(state);

        let req = Request::builder()
            .method("POST")
            .uri("/execute")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"command":"nope"}"#))
            .unwrap();

        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn config_parsing_and_dedup() {
        let yaml = r#"
commands:
  - name: open-url
    command: firefox
    args: ["--new-window"]
"#;
        let parsed: ConfigFile = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(parsed.commands.len(), 1);
        assert_eq!(parsed.commands[0].name, "open-url");

        let mut map = HashMap::new();
        map.insert(parsed.commands[0].name.clone(), parsed.commands[0].clone());
        assert!(map.contains_key("open-url"));
    }
}
