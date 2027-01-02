use std::process::Command;

use serde_json::Value;
use tempfile::tempdir;

fn apprise_bin() -> &'static str {
    env!("CARGO_BIN_EXE_rapprise")
}

fn base_command(data_dir: &std::path::Path) -> Command {
    let mut cmd = Command::new(apprise_bin());
    cmd.env_clear()
        .env("HOME", data_dir)
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("APPRISE_HOME", data_dir)
        .env("APPRISE_URL", "http://apprise.example:8000")
        .env("APPRISE_MCP_PORT", "0")
        .env("APPRISE_MCP_TOKEN", "mcp-secret");
    cmd
}

#[test]
fn setup_plugin_hook_no_repair_emits_json_contract() {
    let dir = tempdir().unwrap();
    let mut cmd = base_command(dir.path());
    let output = cmd
        .args(["setup", "plugin-hook", "--no-repair"])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["exit_policy"], "advisory_failure");
    assert_eq!(json["ran_repair"], false);
    assert_eq!(json["no_repair"], true);
    assert!(json["blocking_failures"].as_array().unwrap().is_empty());
    assert!(
        json["advisory_failures"]
            .as_array()
            .unwrap()
            .iter()
            .any(|failure| failure["code"] == "env_file_missing")
    );
    assert!(!dir.path().join(".env").exists());
}

#[test]
fn setup_repair_creates_env_file_without_upstream_contact() {
    let dir = tempdir().unwrap();
    let missing = dir.path().join("appdata");
    let mut cmd = base_command(&missing);
    let output = cmd.args(["setup", "repair"]).output().unwrap();

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["exit_policy"], "success");
    assert_eq!(json["ran_repair"], true);
    assert_eq!(json["no_repair"], false);

    let env_file = std::fs::read_to_string(missing.join(".env")).unwrap();
    assert!(env_file.contains("APPRISE_URL=http://apprise.example:8000"));
    assert!(env_file.contains("APPRISE_MCP_TOKEN=mcp-secret"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&missing).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(missing.join(".env"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}

#[test]
fn setup_repair_replaces_existing_env_repeatedly() {
    let dir = tempdir().unwrap();
    let appdata = dir.path().join("appdata");
    std::fs::create_dir(&appdata).unwrap();
    std::fs::write(appdata.join(".env"), "APPRISE_URL=http://old.example\n").unwrap();
    for _ in 0..2 {
        let output = base_command(&appdata)
            .args(["setup", "repair"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let env_file = std::fs::read_to_string(appdata.join(".env")).unwrap();
    assert!(env_file.contains("APPRISE_URL=http://apprise.example:8000"));
}

#[test]
fn setup_repair_saves_the_switch_from_google_sign_in_to_a_password() {
    for (before, after) in [
        (
            "APPRISE_MCP_AUTH_MODE=oauth\n",
            Some("APPRISE_MCP_AUTH_MODE=bearer"),
        ),
        ("RUST_LOG=debug\n", None),
    ] {
        let dir = tempdir().unwrap();
        let env_path = dir.path().join(".env");
        std::fs::write(&env_path, before).unwrap();
        let output = base_command(dir.path())
            .env("APPRISE_MCP_AUTH_MODE", "bearer")
            .args(["setup", "repair"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let env_file = std::fs::read_to_string(&env_path).unwrap();
        let mode = env_file.lines().find(|line| line.contains("AUTH_MODE"));
        assert_eq!(mode, after, "{env_file}");
    }
}

#[test]
fn setup_repair_keeps_everything_else_in_the_env_file() {
    let dir = tempdir().unwrap();
    let env_path = dir.path().join(".env");
    std::fs::write(
        &env_path,
        "# my notes\n\
         APPRISE_URL=http://old.example\n\
         \n\
         APPRISE_MCP_ALLOWED_HOSTS=nas.example\n\
         RUST_LOG=debug # noisy\n\
         export MY_OWN=\"two words\"\n",
    )
    .unwrap();

    let repair = || {
        let output = base_command(dir.path())
            .args(["setup", "repair"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        std::fs::read_to_string(&env_path).unwrap()
    };
    let first = repair();
    assert!(
        first.starts_with(
            "# my notes\n\
             APPRISE_URL=http://apprise.example:8000\n\
             \n\
             APPRISE_MCP_ALLOWED_HOSTS=nas.example\n\
             RUST_LOG=debug # noisy\n\
             export MY_OWN=\"two words\"\n"
        ),
        "{first}"
    );
    assert!(first.contains("\nAPPRISE_MCP_TOKEN=mcp-secret\n"));
    assert_eq!(repair(), first, "a second repair must change nothing");
}

#[test]
fn setup_repair_writes_values_that_can_be_read_back() {
    for secret in ["two words", "a#b", "pa$HOME", "it's \"q\" $x \\ y"] {
        let dir = tempdir().unwrap();
        let output = base_command(dir.path())
            .env("APPRISE_MCP_TOKEN", secret)
            .args(["setup", "repair"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let saved = dotenvy::from_path_iter(dir.path().join(".env"))
            .unwrap()
            .map(Result::unwrap)
            .find(|(key, _)| key == "APPRISE_MCP_TOKEN")
            .unwrap();
        assert_eq!(saved.1, secret);
    }
}

#[test]
fn doctor_does_not_complain_about_optional_things() {
    let dir = tempdir().unwrap();
    let output = base_command(dir.path())
        .current_dir(dir.path())
        .env("PATH", "")
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let checks: Value = serde_json::Deserializer::from_str(&text)
        .into_iter()
        .next()
        .unwrap()
        .unwrap();
    for name in ["Config file", "Binary in PATH"] {
        let check = checks
            .as_array()
            .unwrap()
            .iter()
            .find(|check| check["name"] == name)
            .unwrap();
        assert_eq!(check["ok"], true, "{check}");
    }
}

#[cfg(unix)]
#[test]
fn setup_repair_refuses_symlinked_env_file() {
    use std::os::unix::fs::symlink;

    let dir = tempdir().unwrap();
    let appdata = dir.path().join("appdata");
    std::fs::create_dir(&appdata).unwrap();
    let target = dir.path().join("target.env");
    std::fs::write(&target, "KEEP=this\n").unwrap();
    symlink(&target, appdata.join(".env")).unwrap();

    let output = base_command(&appdata)
        .args(["setup", "repair"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("symlink"));
    assert_eq!(std::fs::read_to_string(target).unwrap(), "KEEP=this\n");
}

/// The plugin ships no Claude Code hooks. Setup is operator-invoked
/// (`rapprise setup check` / `setup repair`), not session-triggered.
#[test]
fn plugin_ships_no_hooks() {
    assert!(
        !std::path::Path::new("plugins/apprise/hooks").exists(),
        "plugins/apprise must not ship hooks"
    );
    let manifest: Value = serde_json::from_str(
        &std::fs::read_to_string("plugins/apprise/.claude-plugin/plugin.json").unwrap(),
    )
    .unwrap();
    assert!(
        manifest.get("hooks").is_none(),
        "plugin manifest must not declare hooks"
    );
}

/// `setup plugin-hook` is still a supported CLI entry point for operators and
/// external automation, so `apply_plugin_options()` (run before
/// `Config::load()`) must map `CLAUDE_PLUGIN_OPTION_*` into the binary's
/// `APPRISE_*` env vars. Supplying `APPRISE_URL` only via the plugin option
/// makes the `missing_apprise_url` blocking failure disappear — proving the
/// mapping reaches the loaded config.
#[test]
fn plugin_hook_maps_plugin_options_into_env() {
    let dir = tempdir().unwrap();
    let mut cmd = Command::new(apprise_bin());
    cmd.env_clear()
        .env("HOME", dir.path())
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("APPRISE_HOME", dir.path())
        .env("APPRISE_MCP_PORT", "0")
        // Supply the URL only via the plugin option, not APPRISE_URL directly.
        .env(
            "CLAUDE_PLUGIN_OPTION_APPRISE_URL",
            "http://apprise.example:8000",
        )
        .env("CLAUDE_PLUGIN_OPTION_API_TOKEN", "mcp-secret");
    let output = cmd
        .args(["setup", "plugin-hook", "--no-repair"])
        .output()
        .unwrap();

    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    let blocking: Vec<String> = json["blocking_failures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["code"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(
        !blocking.contains(&"missing_apprise_url".to_string()),
        "APPRISE_URL option should map into APPRISE_URL; blocking: {blocking:?}"
    );
}

#[test]
fn oauth_setup_requires_persistent_encryption_key() {
    let dir = tempdir().unwrap();
    let mut cmd = base_command(dir.path());
    let output = cmd
        .env("APPRISE_MCP_AUTH_MODE", "oauth")
        .env("APPRISE_MCP_PUBLIC_URL", "https://apprise.example.test")
        .env("APPRISE_MCP_GOOGLE_CLIENT_ID", "test-client")
        .env("APPRISE_MCP_GOOGLE_CLIENT_SECRET", "test-secret")
        .env("APPRISE_MCP_AUTH_ADMIN_EMAIL", "admin@example.test")
        .args(["setup", "plugin-hook", "--no-repair"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        report["blocking_failures"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["code"] == "missing_oauth_token_encryption_key")
    );
    assert!(!dir.path().join(".env").exists());
}
