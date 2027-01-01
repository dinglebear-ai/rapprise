//! Verify packaged client manifests and the exact stdio binary entrypoint offline.
use rmcp::{
    model::CallToolRequestParams,
    service::ServiceExt,
    transport::{ConfigureCommandExt, TokioChildProcess},
};
use serde_json::{Value, json};
use std::path::Path;
use tokio::process::Command;

fn read_manifest(relative: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins/apprise");
    serde_json::from_str(&std::fs::read_to_string(root.join(relative)).unwrap()).unwrap()
}

#[test]
fn native_plugin_manifests_agree() {
    let expected = json!({"type":"stdio","command":"rapprise","args":["mcp"]});
    for config in [
        ".codex-mcp.json",
        "codex/mcp.json",
        "codex/.mcp.json",
        "claude/mcp.json",
        "claude/.mcp.json",
    ] {
        assert_eq!(read_manifest(config)["mcpServers"]["apprise"], expected);
    }
    assert_eq!(
        read_manifest(".codex-plugin/plugin.json")["mcpServers"],
        "./.codex-mcp.json"
    );
    assert_eq!(
        read_manifest("claude/.claude-plugin/plugin.json")["mcpServers"],
        "./.mcp.json"
    );
    assert_eq!(
        read_manifest(".mcp.json")["mcpServers"]["apprise"]["args"],
        json!(["mcp"])
    );
    let canonical = include_str!("../plugins/apprise/skills/apprise/SKILL.md");
    for copy in [
        include_str!("../plugins/apprise/claude/skills/apprise/SKILL.md"),
        include_str!("../plugins/apprise/claude/.claude/skills/apprise/SKILL.md"),
        include_str!("../plugins/apprise/codex/skills/apprise/SKILL.md"),
        include_str!("../plugins/apprise/codex/.agents/skills/apprise/SKILL.md"),
    ] {
        assert_eq!(copy, canonical);
    }
}

#[tokio::test]
async fn manifest_entrypoint_lists_typed_tools() {
    let temp = tempfile::tempdir().unwrap();
    // Launch the local release candidate from PATH (no download or install).
    let transport = TokioChildProcess::new(Command::new(env!("CARGO_BIN_EXE_rapprise")).configure(
        |cmd| {
            cmd.arg("mcp")
                .env_clear()
                .env("PATH", std::env::var_os("PATH").unwrap_or_default())
                .env("HOME", temp.path())
                .env("USERPROFILE", temp.path())
                .env("APPRISE_HOME", temp.path())
                .env("APPRISE_URL", "http://127.0.0.1:1")
                .env("RUST_LOG", "warn");
        },
    ))
    .unwrap();
    let service = ().serve(transport).await.unwrap();
    let tools = service.list_tools(Default::default()).await.unwrap();
    assert_eq!(tools.tools.len(), 29);
    assert!(tools.tools.iter().any(|t| t.name == "apprise_notify"));
    let response = service
        .call_tool(CallToolRequestParams::new("apprise_help"))
        .await
        .unwrap();
    assert_ne!(response.is_error, Some(true));
    service.cancel().await.unwrap();
}
