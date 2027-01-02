use anyhow::{Result, bail};
use std::collections::HashMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Instant;

use apprise_mcp::{
    app::AppriseService,
    apprise::NotifyType,
    config::{AuthMode, Config},
};

// ── command enum ──────────────────────────────────────────────────────────────

#[derive(Debug, PartialEq, Eq)]
pub enum CliCommand {
    Setup(SetupCommand),
    Notify {
        body: String,
        tag: Option<String>,
        title: Option<String>,
        notify_type: NotifyType,
    },
    NotifyUrl {
        urls: String,
        body: String,
        title: Option<String>,
        notify_type: NotifyType,
    },
    Health,
    Doctor,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupCommand {
    Check,
    Repair,
    /// Copy this binary into ~/.local/bin so it is callable as a bare command
    /// in the user's own terminal, independent of Claude Code.
    Install,
    PluginHook {
        no_repair: bool,
    },
}

impl CliCommand {
    pub fn parse(args: &[String]) -> Result<Self> {
        let rest: Vec<&str> = args.iter().map(String::as_str).collect();

        match rest.as_slice() {
            ["health"] => Ok(Self::Health),
            ["doctor"] => Ok(Self::Doctor),
            ["help"] => Ok(Self::Help),
            ["setup", "check"] => Ok(Self::Setup(SetupCommand::Check)),
            ["setup", "repair"] => Ok(Self::Setup(SetupCommand::Repair)),
            ["setup", "install"] => Ok(Self::Setup(SetupCommand::Install)),
            ["setup", "plugin-hook"] => {
                Ok(Self::Setup(SetupCommand::PluginHook { no_repair: false }))
            }
            ["setup", "plugin-hook", "--no-repair"] => {
                Ok(Self::Setup(SetupCommand::PluginHook { no_repair: true }))
            }

            ["notify", body, rest @ ..] => {
                let options = parse_notification_flags(rest, true)?;
                Ok(Self::Notify {
                    body: body.to_string(),
                    tag: options.tag,
                    title: options.title,
                    notify_type: options.notify_type,
                })
            }

            ["notify-url", urls, body, rest @ ..] => {
                let options = parse_notification_flags(rest, false)?;
                Ok(Self::NotifyUrl {
                    urls: urls.to_string(),
                    body: body.to_string(),
                    title: options.title,
                    notify_type: options.notify_type,
                })
            }

            _ => bail!(
                "Unknown command. Run with --help for usage.\n\n\
                 Commands:\n\
                   notify <body> [--tag TAG] [--title T] [--type info|success|warning|failure]\n\
                   notify-url <urls> <body> [--title T] [--type ...]\n\
                   health\n\
                   help"
            ),
        }
    }
}

pub async fn run(service: &AppriseService, cmd: CliCommand, json: bool) -> Result<()> {
    if let CliCommand::Help = cmd {
        print!("{}", HELP_TEXT);
        return Ok(());
    }

    if let CliCommand::Doctor = cmd {
        let config = Config::load()?;
        run_doctor(&config, json).await?;
        return Ok(());
    }

    let result = match cmd {
        CliCommand::Health => service.health().await?,
        CliCommand::Help | CliCommand::Doctor | CliCommand::Setup(_) => unreachable!(),
        CliCommand::Notify {
            body,
            tag,
            title,
            notify_type,
        } => match tag.as_deref() {
            Some(t) => {
                service
                    .notify(t, title.as_deref(), &body, &notify_type)
                    .await?
            }
            None => {
                service
                    .notify_all(title.as_deref(), &body, &notify_type)
                    .await?
            }
        },
        CliCommand::NotifyUrl {
            urls,
            body,
            title,
            notify_type,
        } => {
            service
                .notify_url(&urls, title.as_deref(), &body, &notify_type)
                .await?
        }
    };

    if json {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        // Pretty-print key fields for human consumption
        if let Some(obj) = result.as_object() {
            for (k, v) in obj {
                let owned;
                let val = if let Some(s) = v.as_str() {
                    s
                } else {
                    owned = v.to_string();
                    &owned
                };
                println!("{k}: {val}");
            }
        } else {
            println!("{result}");
        }
    }

    Ok(())
}

// ── setup command ────────────────────────────────────────────────────────────

#[derive(Debug, serde::Serialize)]
struct SetupFailure {
    code: &'static str,
    message: String,
}

#[derive(Debug, serde::Serialize)]
struct SetupReport {
    exit_policy: &'static str,
    ran_repair: bool,
    no_repair: bool,
    blocking_failures: Vec<SetupFailure>,
    advisory_failures: Vec<SetupFailure>,
}

impl SetupReport {
    fn new(no_repair: bool) -> Self {
        Self {
            exit_policy: "success",
            ran_repair: false,
            no_repair,
            blocking_failures: Vec::new(),
            advisory_failures: Vec::new(),
        }
    }

    fn finish(mut self) -> Self {
        self.exit_policy = if !self.blocking_failures.is_empty() {
            "blocking_failure"
        } else if !self.advisory_failures.is_empty() {
            "advisory_failure"
        } else {
            "success"
        };
        self
    }
}

/// Translate Claude Code plugin options (`CLAUDE_PLUGIN_OPTION_*`) into the
/// `APPRISE_*` process env vars the binary reads, before `Config::load()` runs.
///
/// This replaces the former `plugin-setup.sh` wrapper: the binary now owns the
/// env-var mapping itself, so the plugin hook calls the binary directly. apprise
/// is template-style — `Config::load()` runs before `run_setup`/`setup_check`
/// validate the pre-loaded `&Config` — so this MUST be called before the load
/// (in `main`, in the setup branch, just before `Config::load()`), not inside
/// the handler. Values containing newlines/CR are skipped, mirroring the
/// script's `reject_unsafe_value` guard.
///
/// No `CLAUDE_PLUGIN_DATA` → `APPRISE_HOME` mapping is needed: `setup_data_dir()`
/// resolves the canonical `~/.apprise/` appdata dir (honoring an explicit
/// `APPRISE_HOME` override) — the same place the binary loads `.env` from.
pub fn plugin_overrides() -> Vec<(String, String)> {
    // CLAUDE_PLUGIN_OPTION_<OPT> -> <APPRISE_ENVVAR>
    let map = [
        ("CLAUDE_PLUGIN_OPTION_API_TOKEN", "APPRISE_MCP_TOKEN"),
        ("CLAUDE_PLUGIN_OPTION_MCP_PORT", "APPRISE_MCP_PORT"),
        ("CLAUDE_PLUGIN_OPTION_APPRISE_URL", "APPRISE_URL"),
        ("CLAUDE_PLUGIN_OPTION_APPRISE_TOKEN", "APPRISE_TOKEN"),
        ("CLAUDE_PLUGIN_OPTION_NO_AUTH", "APPRISE_MCP_NO_AUTH"),
        ("CLAUDE_PLUGIN_OPTION_AUTH_MODE", "APPRISE_MCP_AUTH_MODE"),
        ("CLAUDE_PLUGIN_OPTION_PUBLIC_URL", "APPRISE_MCP_PUBLIC_URL"),
        (
            "CLAUDE_PLUGIN_OPTION_GOOGLE_CLIENT_ID",
            "APPRISE_MCP_GOOGLE_CLIENT_ID",
        ),
        (
            "CLAUDE_PLUGIN_OPTION_GOOGLE_CLIENT_SECRET",
            "APPRISE_MCP_GOOGLE_CLIENT_SECRET",
        ),
        (
            "CLAUDE_PLUGIN_OPTION_AUTH_ADMIN_EMAIL",
            "APPRISE_MCP_AUTH_ADMIN_EMAIL",
        ),
    ];
    map.into_iter()
        .filter_map(|(opt, dest)| {
            if let Some(v) = std::env::var_os(opt) {
                let s = v.to_string_lossy();
                if s.is_empty() || s.contains('\n') || s.contains('\r') {
                    return None;
                }
                return Some((dest.to_string(), s.into_owned()));
            }
            None
        })
        .collect()
}

pub async fn run_setup(config: &Config, command: SetupCommand) -> Result<()> {
    let report = match command {
        SetupCommand::Check => setup_check(config, true),
        SetupCommand::Repair => setup_repair(config)?,
        SetupCommand::Install => {
            let dest = install_self()?;
            println!("installed -> {}", dest.display());
            return Ok(());
        }
        SetupCommand::PluginHook { no_repair } => setup_plugin_hook(config, no_repair)?,
    };

    println!("{}", serde_json::to_string_pretty(&report)?);
    if !report.blocking_failures.is_empty() {
        bail!("setup failed with one or more blocking failures");
    }
    Ok(())
}

/// Copy the running binary into `~/.local/bin/<name>` so it is callable as a
/// bare command in the user's own terminal, independent of Claude Code. Copy
/// (not symlink) so it survives `/plugin update`. std + anyhow only.
fn install_self() -> anyhow::Result<std::path::PathBuf> {
    let exe = std::env::current_exe()?;
    let name = exe
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("no binary name"))?;
    let home = std::env::var_os("HOME").ok_or_else(|| anyhow::anyhow!("HOME is not set"))?;
    let bin_dir = std::path::PathBuf::from(home).join(".local").join("bin");
    std::fs::create_dir_all(&bin_dir)?;
    let dest = bin_dir.join(name);
    if dest == exe {
        return Ok(dest);
    }
    let tmp = bin_dir.join(format!(".{}.tmp", name.to_string_lossy()));
    std::fs::copy(&exe, &tmp)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&tmp, &dest).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    let on_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d == bin_dir))
        .unwrap_or(false);
    if !on_path {
        eprintln!(
            "note: {} is not on your PATH; add:  export PATH=\"$HOME/.local/bin:$PATH\"",
            bin_dir.display()
        );
    }
    Ok(dest)
}

fn setup_plugin_hook(config: &Config, no_repair: bool) -> Result<SetupReport> {
    if let Err(e) = install_self() {
        eprintln!("setup plugin-hook: self-install skipped: {e}");
    }
    let initial = setup_check(config, no_repair);
    if initial.blocking_failures.is_empty() || no_repair {
        return Ok(initial);
    }
    setup_repair(config)
}

fn setup_check(config: &Config, no_repair: bool) -> SetupReport {
    let mut report = SetupReport::new(no_repair);
    let data_dir = setup_data_dir();

    if !data_dir.is_dir() {
        report.blocking_failures.push(SetupFailure {
            code: "appdata_missing",
            message: format!("appdata directory does not exist: {}", data_dir.display()),
        });
    }
    let env_path = data_dir.join(".env");
    if !env_path.is_file() {
        report.advisory_failures.push(SetupFailure {
            code: "env_file_missing",
            message: format!(
                "{} does not exist; setup repair will create one, but process env can supply values",
                env_path.display()
            ),
        });
    }

    if config.apprise.url.is_empty() {
        report.blocking_failures.push(SetupFailure {
            code: "missing_apprise_url",
            message: "APPRISE_URL is required".into(),
        });
    }

    validate_setup_auth(config, &mut report);
    check_setup_port(config.mcp.port, &mut report);

    report.finish()
}

fn setup_repair(config: &Config) -> Result<SetupReport> {
    let data_dir = setup_data_dir();
    std::fs::create_dir_all(&data_dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&data_dir, std::fs::Permissions::from_mode(0o700))?;
    }
    write_setup_env(&data_dir, config)?;

    let mut report = setup_check(config, false);
    report.ran_repair = true;
    if report
        .blocking_failures
        .iter()
        .any(|failure| failure.code == "appdata_missing")
    {
        report = setup_check(config, false);
        report.ran_repair = true;
    }

    Ok(report.finish())
}

fn validate_setup_auth(config: &Config, report: &mut SetupReport) {
    if config.mcp.no_auth {
        return;
    }

    if config.mcp.auth.mode == AuthMode::OAuth {
        if config
            .mcp
            .auth
            .public_url
            .as_deref()
            .unwrap_or("")
            .is_empty()
        {
            report.blocking_failures.push(SetupFailure {
                code: "missing_oauth_public_url",
                message: "APPRISE_MCP_PUBLIC_URL is required for OAuth mode".into(),
            });
        }
        if config
            .mcp
            .auth
            .google_client_id
            .as_deref()
            .unwrap_or("")
            .is_empty()
        {
            report.blocking_failures.push(SetupFailure {
                code: "missing_oauth_client_id",
                message: "APPRISE_MCP_GOOGLE_CLIENT_ID is required for OAuth mode".into(),
            });
        }
        if config
            .mcp
            .auth
            .google_client_secret
            .as_deref()
            .unwrap_or("")
            .is_empty()
        {
            report.blocking_failures.push(SetupFailure {
                code: "missing_oauth_client_secret",
                message: "APPRISE_MCP_GOOGLE_CLIENT_SECRET is required for OAuth mode".into(),
            });
        }
        if config
            .mcp
            .auth
            .token_encryption_key
            .as_deref()
            .unwrap_or("")
            .is_empty()
        {
            report.blocking_failures.push(SetupFailure {
                code: "missing_oauth_token_encryption_key",
                message: "APPRISE_MCP_TOKEN_ENCRYPTION_KEY is required for OAuth mode".into(),
            });
        }
        if config.mcp.auth.admin_email.is_empty() {
            report.blocking_failures.push(SetupFailure {
                code: "missing_oauth_admin_email",
                message: "APPRISE_MCP_AUTH_ADMIN_EMAIL is required for OAuth mode".into(),
            });
        }
    } else if config.mcp.api_token.as_deref().unwrap_or("").is_empty() {
        report.blocking_failures.push(SetupFailure {
            code: "missing_mcp_token",
            message: "APPRISE_MCP_TOKEN is required unless no_auth or OAuth mode is enabled".into(),
        });
    }
}

fn check_setup_port(port: u16, report: &mut SetupReport) {
    if TcpListener::bind(("127.0.0.1", port)).is_err() {
        report.advisory_failures.push(SetupFailure {
            code: "mcp_port_in_use",
            message: format!("MCP port {port} is already in use"),
        });
    }
}

fn setup_data_dir() -> PathBuf {
    // Canonical service appdata dir (~/.apprise/ or /data) — the same location the
    // binary loads `.env` from (`config::load_dotenv`), so the plugin hook's writes
    // and the server's reads always agree. An explicit `APPRISE_HOME` override is
    // honored; `CLAUDE_PLUGIN_DATA` is intentionally NOT consulted.
    apprise_mcp::config::default_data_dir()
}

/// Saves the current settings to `.env` and leaves everything else in the file alone.
fn write_setup_env(data_dir: &Path, config: &Config) -> Result<()> {
    let env_path = data_dir.join(".env");
    if std::fs::symlink_metadata(&env_path).is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        bail!(
            "refusing to overwrite symlinked environment file: {}",
            env_path.display()
        );
    }
    let existing = match std::fs::read_to_string(&env_path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };

    let mut settings = setup_env_settings(config);
    // Only replaces a mode that is already there: a new line would hide `config.toml`.
    if config.mcp.auth.mode != AuthMode::OAuth
        && parse_env(&existing)?.contains_key("APPRISE_MCP_AUTH_MODE")
    {
        settings.push(("APPRISE_MCP_AUTH_MODE", "bearer".into()));
    }

    let merged = merge_env(&existing, &settings)?;
    if merged != existing {
        replace_file_atomically(data_dir, &env_path, merged.as_bytes())?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&env_path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn setup_env_settings(config: &Config) -> Vec<(&'static str, String)> {
    let mcp = &config.mcp;
    let mut settings = vec![
        ("APPRISE_URL", config.apprise.url.clone()),
        ("APPRISE_MCP_HOST", mcp.host.clone()),
        ("APPRISE_MCP_PORT", mcp.port.to_string()),
        ("APPRISE_MCP_NO_AUTH", mcp.no_auth.to_string()),
    ];
    if !config.apprise.token.is_empty() {
        settings.push(("APPRISE_TOKEN", config.apprise.token.clone()));
    }
    if let Some(token) = mcp.api_token.as_ref().filter(|value| !value.is_empty()) {
        settings.push(("APPRISE_MCP_TOKEN", token.clone()));
    }
    if mcp.auth.mode == AuthMode::OAuth {
        settings.push(("APPRISE_MCP_AUTH_MODE", "oauth".into()));
        for (key, value) in [
            ("APPRISE_MCP_PUBLIC_URL", &mcp.auth.public_url),
            ("APPRISE_MCP_GOOGLE_CLIENT_ID", &mcp.auth.google_client_id),
            (
                "APPRISE_MCP_GOOGLE_CLIENT_SECRET",
                &mcp.auth.google_client_secret,
            ),
            (
                "APPRISE_MCP_TOKEN_ENCRYPTION_KEY",
                &mcp.auth.token_encryption_key,
            ),
        ] {
            if let Some(value) = value {
                settings.push((key, value.clone()));
            }
        }
        if !mcp.auth.admin_email.is_empty() {
            settings.push(("APPRISE_MCP_AUTH_ADMIN_EMAIL", mcp.auth.admin_email.clone()));
        }
    }
    settings
}

/// Puts `settings` into the text of an `.env` file. Comments, settings that are not in
/// the list and lines that already hold the right value stay exactly as they were.
fn merge_env(existing: &str, settings: &[(&str, String)]) -> Result<String> {
    for (key, value) in settings {
        if value.contains(['\n', '\r']) {
            bail!("refusing to write a multiline value for {key} to the setup environment file");
        }
    }

    let before = parse_env(existing)?;
    let mut lines: Vec<String> = existing.lines().map(String::from).collect();
    for (key, value) in settings {
        if before.get(*key) == Some(value) {
            continue;
        }
        let line = format!("{key}={}", quote_env_value(value));
        // The last line for a key is the one that counts when the file is read.
        match lines
            .iter()
            .rposition(|line| env_line_key(line) == Some(*key))
        {
            Some(index) => lines[index] = line,
            None => lines.push(line),
        }
    }

    let mut merged = lines.join("\n");
    if !merged.is_empty() {
        merged.push('\n');
    }
    if existing.trim_end_matches('\n') == merged.trim_end_matches('\n') {
        return Ok(existing.to_owned());
    }

    // Read the result back, so that a file this can't edit safely is left untouched.
    let mut expected = before;
    for (key, value) in settings {
        expected.insert((*key).to_owned(), value.clone());
    }
    if !parse_env(&merged).is_ok_and(|actual| actual == expected) {
        bail!("could not update the environment file without changing other settings in it");
    }
    Ok(merged)
}

fn parse_env(contents: &str) -> Result<HashMap<String, String>> {
    dotenvy::from_read_iter(contents.as_bytes())
        .collect::<std::result::Result<_, _>>()
        // The parser's own message repeats the line, which can hold a password.
        .map_err(|_| anyhow::anyhow!("the environment file has a line that can't be read"))
}

fn env_line_key(line: &str) -> Option<&str> {
    let (key, _) = line.trim_start().split_once('=')?;
    Some(key.strip_prefix("export ").unwrap_or(key).trim())
}

fn quote_env_value(value: &str) -> String {
    let plain = value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_./:@,+=%".contains(c));
    if plain {
        value.to_owned()
    } else if value.contains('\'') {
        let escaped = value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('$', "\\$");
        format!("\"{escaped}\"")
    } else {
        format!("'{value}'")
    }
}

fn replace_file_atomically(directory: &Path, destination: &Path, contents: &[u8]) -> Result<()> {
    use std::io::Write;

    let mut temporary = tempfile::Builder::new()
        .prefix(".env.tmp.")
        .tempfile_in(directory)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(destination)
        .map_err(|error| error.error)?;

    #[cfg(unix)]
    std::fs::File::open(directory)?.sync_all()?;
    Ok(())
}

// ── help text ─────────────────────────────────────────────────────────────────

const HELP_TEXT: &str = "\
apprise-mcp — Apprise universal push notification bridge

Commands:
  notify <body> [--tag TAG] [--title T] [--type info|success|warning|failure]
                      Send a notification to all services (or to one tag).
  notify-url <urls> <body> [--title T] [--type ...]
                      Stateless one-off notification to an Apprise URL schema.
  health              Check the Apprise API server health endpoint.
  doctor              Pre-flight environment validation.
  setup check         Check plugin setup without mutating appdata.
  setup repair        Create missing appdata/env setup files.
  setup plugin-hook [--no-repair]
                      Plugin hook JSON setup contract.
  help                Show this help text.

Options:
  --json              Output raw JSON instead of pretty-printed fields.
  --help, -h          Show usage (full environment variable reference).
  --version, -V       Print version.

Notification types:
  info (default)  success  warning  failure

Note: apprise-mcp connects to the Apprise API Server (not the Python library directly).
      Set APPRISE_URL to your running Apprise API server (e.g. http://localhost:8000).
";

// ── flag helpers ──────────────────────────────────────────────────────────────

struct NotificationFlags {
    tag: Option<String>,
    title: Option<String>,
    notify_type: NotifyType,
}

fn parse_notification_flags(args: &[&str], allow_tag: bool) -> Result<NotificationFlags> {
    let mut tag = None;
    let mut title = None;
    let mut notify_type = None;
    let mut index = 0;
    while index < args.len() {
        let flag = args[index];
        if !matches!(flag, "--tag" | "--title" | "--type") {
            bail!("unknown option {flag:?}");
        }
        if flag == "--tag" && !allow_tag {
            bail!("--tag is not valid for notify-url");
        }
        let value = args
            .get(index + 1)
            .filter(|value| !value.starts_with("--"))
            .ok_or_else(|| anyhow::anyhow!("{flag} requires a value"))?;
        match flag {
            "--tag" if tag.is_none() => tag = Some((*value).to_string()),
            "--title" if title.is_none() => title = Some((*value).to_string()),
            "--type" if notify_type.is_none() => {
                notify_type = Some(NotifyType::from_str_opt(value).ok_or_else(|| {
                    anyhow::anyhow!("--type must be info|success|warning|failure, got {value:?}")
                })?);
            }
            _ => bail!("duplicate option {flag}"),
        }
        index += 2;
    }
    Ok(NotificationFlags {
        tag,
        title,
        notify_type: notify_type.unwrap_or_default(),
    })
}

#[cfg(test)]
mod parse_tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).into()).collect()
    }

    #[test]
    fn parses_complete_notify_command() {
        let command = CliCommand::parse(&strings(&[
            "notify", "hello", "--tag", "ops", "--title", "Alert", "--type", "warning",
        ]))
        .unwrap();
        assert_eq!(
            command,
            CliCommand::Notify {
                body: "hello".into(),
                tag: Some("ops".into()),
                title: Some("Alert".into()),
                notify_type: NotifyType::Warning,
            }
        );
    }

    #[test]
    fn rejects_unknown_duplicate_and_dangling_flags() {
        assert!(CliCommand::parse(&strings(&["notify", "hello", "--bogus", "x"])).is_err());
        assert!(CliCommand::parse(&strings(&["notify", "hello", "--tag"])).is_err());
        assert!(
            CliCommand::parse(&strings(&[
                "notify", "hello", "--tag", "one", "--tag", "two",
            ]))
            .is_err()
        );
        assert!(CliCommand::parse(&strings(&["setup", "plugin-hook", "--surprise",])).is_err());
    }
}

// ── doctor command ────────────────────────────────────────────────────────────

#[derive(serde::Serialize)]
struct DoctorCheck {
    category: &'static str,
    name: String,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    latency_ms: Option<u64>,
}

impl DoctorCheck {
    fn pass(category: &'static str, name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            category,
            name: name.into(),
            ok: true,
            value: Some(value.into()),
            hint: None,
            latency_ms: None,
        }
    }

    fn warn(category: &'static str, name: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            category,
            name: name.into(),
            ok: false,
            value: None,
            hint: Some(hint.into()),
            latency_ms: None,
        }
    }
}

pub async fn run_doctor(config: &Config, json: bool) -> Result<()> {
    let mut checks: Vec<DoctorCheck> = Vec::new();

    // ── 1. Config ─────────────────────────────────────────────────────────────
    let data_dir = apprise_mcp::config::default_data_dir();

    // Config file. The server reads it from the folder it starts in, and it is optional.
    checks.push(DoctorCheck::pass(
        "config",
        "Config file",
        if Path::new("config.toml").is_file() {
            "config.toml in this folder"
        } else {
            "no config.toml in this folder (optional)"
        },
    ));

    // Data directory writable
    {
        let writable = std::fs::create_dir_all(&data_dir)
            .ok()
            .and_then(|_| {
                let test = data_dir.join(".write_test");
                std::fs::write(&test, b"").ok()?;
                std::fs::remove_file(&test).ok()?;
                Some(())
            })
            .is_some();
        if writable {
            checks.push(DoctorCheck::pass(
                "config",
                "Data directory",
                "~/.apprise/ (writable)",
            ));
        } else {
            checks.push(DoctorCheck::warn(
                "config",
                "Data directory",
                "~/.apprise/ is not writable — check permissions",
            ));
        }
    }

    // Log directory
    {
        let log_dir = data_dir.join("logs");
        let size_mb = dir_size_mb(&log_dir);
        let writable = std::fs::create_dir_all(&log_dir)
            .ok()
            .and_then(|_| {
                let test = log_dir.join(".write_test");
                std::fs::write(&test, b"").ok()?;
                std::fs::remove_file(&test).ok()?;
                Some(())
            })
            .is_some();
        if writable {
            let val = match size_mb {
                Some(mb) => format!("~/.apprise/logs/ (writable, {mb:.1} MB)"),
                None => "~/.apprise/logs/ (writable)".into(),
            };
            checks.push(DoctorCheck::pass("config", "Log directory", val));
        } else {
            checks.push(DoctorCheck::warn(
                "config",
                "Log directory",
                "~/.apprise/logs/ is not writable — check permissions",
            ));
        }
    }

    // Binary in PATH. npx and Docker work without it, so a missing one is not a problem.
    checks.push(DoctorCheck::pass(
        "config",
        "Binary in PATH",
        which_binary("rapprise").unwrap_or_else(|| {
            "no rapprise in PATH (only needed to start it by name; npx and Docker don't)".into()
        }),
    ));

    // ── 2. Service credentials ────────────────────────────────────────────────

    // APPRISE_URL (REQUIRED)
    let apprise_url = std::env::var("APPRISE_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| {
            if !config.apprise.url.is_empty() {
                Some(config.apprise.url.clone())
            } else {
                None
            }
        });

    match &apprise_url {
        Some(url) => {
            checks.push(DoctorCheck::pass(
                "credentials",
                "APPRISE_URL",
                format!("{url} (set)"),
            ));
        }
        None => {
            checks.push(DoctorCheck::warn(
                "credentials",
                "APPRISE_URL",
                "not set — REQUIRED: set APPRISE_URL to your Apprise API Server URL (e.g. http://localhost:8000)",
            ));
        }
    }

    // APPRISE_TOKEN (optional — warn if server may require auth)
    {
        let token_set = std::env::var("APPRISE_TOKEN")
            .ok()
            .filter(|v| !v.is_empty())
            .is_some()
            || !config.apprise.token.is_empty();

        if token_set {
            checks.push(DoctorCheck::pass("credentials", "APPRISE_TOKEN", "set"));
        } else {
            // Optional — warn but don't fail
            let mut c = DoctorCheck::warn(
                "credentials",
                "APPRISE_TOKEN",
                "not set — optional, but required if your Apprise API server has auth enabled",
            );
            c.ok = true; // treat as warning, not failure
            checks.push(c);
        }
    }

    // ── 3. Connectivity ───────────────────────────────────────────────────────
    if let Some(ref url) = apprise_url {
        let health_url = format!("{}/status", url.trim_end_matches('/'));
        let start = Instant::now();
        let result = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .ok()
            .map(|c| {
                let health_url = health_url.clone();
                async move { c.get(&health_url).send().await }
            });

        let connectivity = if let Some(fut) = result {
            match fut.await {
                Ok(resp) => {
                    let elapsed = start.elapsed().as_millis() as u64;
                    let status = resp.status();
                    let mut c = DoctorCheck::pass(
                        "connectivity",
                        "Upstream reachable",
                        format!("{health_url} → {status} ({elapsed} ms)"),
                    );
                    c.latency_ms = Some(elapsed);
                    if !status.is_success() {
                        c.ok = false;
                        c.hint = Some(format!(
                            "Apprise API server returned {status} — check APPRISE_URL and server status"
                        ));
                        c.value = None;
                    }
                    c
                }
                Err(e) => DoctorCheck::warn(
                    "connectivity",
                    "Upstream reachable",
                    format!("could not reach {health_url}: {e}"),
                ),
            }
        } else {
            DoctorCheck::warn(
                "connectivity",
                "Upstream reachable",
                "could not build HTTP client",
            )
        };
        checks.push(connectivity);
    } else {
        checks.push(DoctorCheck::warn(
            "connectivity",
            "Upstream reachable",
            "skipped — APPRISE_URL not set",
        ));
    }

    // ── 4. MCP port ───────────────────────────────────────────────────────────
    {
        let port = config.mcp.port;
        let available = TcpListener::bind(format!("127.0.0.1:{port}")).is_ok();
        if available {
            checks.push(DoctorCheck::pass(
                "mcp",
                format!("MCP port {port}"),
                "available",
            ));
        } else {
            checks.push(DoctorCheck::warn(
                "mcp",
                format!("MCP port {port}"),
                format!("port {port} already in use — change APPRISE_MCP_PORT if needed"),
            ));
        }
    }

    // ── 5. Apprise API note ───────────────────────────────────────────────────
    {
        let mut note = DoctorCheck::pass(
            "mcp",
            "Apprise API mode",
            "connects to Apprise API Server (not the Python library directly)",
        );
        note.ok = true;
        checks.push(note);
    }

    // ── Output ────────────────────────────────────────────────────────────────
    let issues = checks.iter().filter(|c| !c.ok).count();

    if json {
        println!("{}", serde_json::to_string_pretty(&checks)?);
    } else {
        print_doctor_report(&checks);
    }

    if issues > 0 {
        bail!("doctor found {issues} failing check(s)");
    }
    Ok(())
}

fn print_doctor_report(checks: &[DoctorCheck]) {
    let version = env!("CARGO_PKG_VERSION");
    println!();
    println!("apprise-mcp v{version} — environment check");
    println!();

    let categories = [
        ("config", "Config"),
        ("credentials", "Service credentials"),
        ("connectivity", "Connectivity"),
        ("mcp", "MCP server"),
    ];

    for (key, label) in &categories {
        let section: Vec<&DoctorCheck> = checks.iter().filter(|c| c.category == *key).collect();
        if section.is_empty() {
            continue;
        }
        println!("  {label}");
        println!("  {}", "─".repeat(44));
        for c in &section {
            let icon = if c.ok { "✓" } else { "✗" };
            let name = &c.name;
            if c.ok {
                let val = c.value.as_deref().unwrap_or("ok");
                println!("  {icon} {name:<20} {val}");
            } else {
                println!("  {icon} {name}");
                if let Some(hint) = &c.hint {
                    println!("    → {hint}");
                }
            }
        }
        println!();
    }

    let issues = checks.iter().filter(|c| !c.ok).count();
    println!("  {}", "━".repeat(44));
    if issues == 0 {
        println!("  All checks passed.");
    } else {
        println!("  {issues} issue(s) found. Fix them before running: rapprise serve");
    }
    println!();
}

fn which_binary(name: &str) -> Option<String> {
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path).find_map(|dir| {
            let candidate = dir.join(name);
            if candidate.is_file() {
                candidate.to_str().map(|s| s.to_string())
            } else {
                None
            }
        })
    })
}

fn dir_size_mb(path: &std::path::Path) -> Option<f64> {
    let mut total: u64 = 0;
    for entry in std::fs::read_dir(path).ok()?.flatten() {
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            total += meta.len();
        }
    }
    Some(total as f64 / (1024.0 * 1024.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_replace_overwrites_an_existing_destination() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join(".env");
        std::fs::write(&destination, "old").unwrap();

        replace_file_atomically(directory.path(), &destination, b"new").unwrap();

        assert_eq!(std::fs::read(&destination).unwrap(), b"new");
    }
}
