//! Client-visible initialize metadata and registry consistency.

use rmcp::service::ServiceExt;
use serde_json::{Value, json};

#[tokio::test]
async fn initialize_metadata_matches_registry_and_tool_guidance() {
    let mut state = apprise_mcp::testing::stub_state();
    state.config.server_name = "custom-server-name".into();
    let server = apprise_mcp::mcp::rmcp_server(state);
    let registry: Value = serde_json::from_str(include_str!("../server.json")).unwrap();
    // In-process transport, no upstream call, no live authentication or network.
    let (client_io, server_io) = tokio::io::duplex(16 * 1024);
    let server_task = tokio::spawn(async move {
        let service = server.serve(server_io).await.unwrap();
        service.waiting().await.unwrap();
    });
    let service = ().serve(client_io).await.unwrap();
    let info = service.peer_info().expect("initialize peer metadata");
    let serialized = serde_json::to_value(info.as_ref()).unwrap();
    assert_eq!(
        serialized["serverInfo"]["name"],
        json!("custom-server-name")
    );
    assert_eq!(serialized["serverInfo"]["title"], registry["title"]);
    assert_eq!(
        serialized["serverInfo"]["description"],
        registry["description"]
    );
    assert_eq!(serialized["serverInfo"]["version"], registry["version"]);
    assert!(serialized["capabilities"]["tools"].is_object());
    let instructions = serialized["instructions"].as_str().unwrap();
    for marker in [
        "apprise_notify",
        "apprise:notify",
        "apprise:admin",
        "confirm=true",
        "apprise_notify_url",
        "apprise_status",
        "apprise_help",
    ] {
        assert!(
            instructions.contains(marker),
            "missing instruction marker {marker}"
        );
    }

    // Discover actual MCP descriptors and their schema resource. Safety hints
    // must be identical on both surfaces and explicitly present for every tool.
    let discovered = service.list_tools(Default::default()).await.unwrap();
    let listed = serde_json::to_value(discovered).unwrap();
    let tools = listed["tools"].as_array().unwrap();
    let resource = service
        .read_resource(rmcp::model::ReadResourceRequestParams::new(
            "apprise://schema/mcp-tool",
        ))
        .await
        .unwrap();
    let resource = serde_json::to_value(resource).unwrap();
    let schema: Value =
        serde_json::from_str(resource["contents"][0]["text"].as_str().unwrap()).unwrap();
    let schema = schema.as_array().unwrap();
    let read_only = [
        "apprise_help",
        "apprise_status",
        "apprise_health",
        "apprise_config_health",
        "apprise_details",
        "apprise_metrics",
        "apprise_configs",
        "apprise_destinations",
        "apprise_config_auth",
        "apprise_resolve",
        "apprise_reminders",
        "apprise_reminder_list",
        "apprise_reminder_preview",
        "apprise_reminder_holidays",
        "apprise_reminder_limits",
        "apprise_reminder_get",
        "apprise_reminder_diagnostics",
    ];
    let additive = [
        "apprise_notify",
        "apprise_notify_url",
        "apprise_reminder_create",
        "apprise_reminder_test",
    ];
    let destructive = [
        "apprise",
        "apprise_config_move",
        "apprise_config_delete",
        "apprise_reminder_set_limits",
        "apprise_reminder_update",
        "apprise_reminder_replace",
        "apprise_reminder_delete",
        "apprise_reminder_skip",
    ];
    let no_arguments = [
        "apprise_help",
        "apprise_status",
        "apprise_health",
        "apprise_metrics",
        "apprise_configs",
        "apprise_reminders",
    ];
    assert_eq!(
        tools.len(),
        read_only.len() + additive.len() + destructive.len()
    );
    assert_eq!(tools.len(), schema.len());
    let mut seen = std::collections::HashSet::new();
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        assert!(seen.insert(name), "duplicate tool {name}");
        assert!(
            read_only.contains(&name) || additive.contains(&name) || destructive.contains(&name),
            "unclassified {name}"
        );
        let expected = json!({"readOnlyHint": read_only.contains(&name), "destructiveHint": destructive.contains(&name)});
        assert_eq!(tool["annotations"], expected, "{name}");
        let raw = schema.iter().find(|t| t["name"] == name).unwrap();
        assert_eq!(raw["annotations"], expected, "{name} resource");
        if no_arguments.contains(&name) {
            assert_eq!(
                tool["inputSchema"],
                json!({"type":"object","properties":{},"required":[],"additionalProperties":false}),
                "{name}"
            );
        }
    }

    service.cancel().await.unwrap();
    server_task.await.unwrap();
}
