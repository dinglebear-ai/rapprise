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
        assert_eq!(
            tool["outputSchema"], raw["outputSchema"],
            "{name} output schema resource"
        );
        assert_eq!(tool["outputSchema"]["type"], "object", "{name} output type");
        assert!(
            tool["outputSchema"]["anyOf"]
                .as_array()
                .is_some_and(|v| v.len() >= 2),
            "{name} typed output variants"
        );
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
#[tokio::test]
async fn every_operation_returns_typed_structured_and_unchanged_text() {
    use apprise_mcp::{app::AppriseService, apprise::AppriseClient, config::AppriseConfig};
    use axum::{
        Router,
        http::{Method, Uri},
        routing::any,
    };
    use rmcp::model::CallToolRequestParams;
    const ID: &str = "00112233445566778899aabbccddeeff";
    let app = Router::new().fallback(any(|method: Method, uri: Uri| async move {
        let path = uri.path();
        let output = match path {
            "/status" | "/status/fixture" => json!({"status":"healthy"}),
            "/notify" | "/notify/fixture" | "/notify/" => json!({"ok":true}),
            "/cfg" => json!(["fixture"]),
            "/auth/fixture" => json!({"mode":"open"}),
            "/details" => json!({"version":"fixture","schemas":[{"service_name":"Fixture","protocols":["fixture"]}]}),
            "/json/urls/fixture" => json!({"tags":["ops"],"urls":[{"service_name":"Fixture","enabled":true}]}),
            "/resolve/fixture" => json!({"urls":[{"service":"Fixture","valid":true}]}),
            "/reminders" => json!({"reminders":[{"id":ID,"enabled":true}]}),
            "/reminder/fixture" if method == Method::GET => json!({"reminders":[{"id":ID,"enabled":true}]}),
            "/reminder/fixture/preview" => json!({"next":[123],"nudges_ignored":false}),
            "/reminder/fixture/holidays" => json!({"holidays":[{"date":"2027-01-01","name":"Fixture"}]}),
            "/reminder/fixture/limits" => json!({"limits":{"reminders":3},"rules":{}}),
            "/move/fixture" | "/del/fixture" => json!({"ok":true}),
            _ if path.ends_with("/diagnostics") => json!({"diagnostics":{"upcoming":[123],"format":"text"}}),
            _ if path.ends_with("/test") || method == Method::DELETE => json!({"ok":true}),
            _ => json!({"reminder":{"id":ID,"enabled":true,"next":null}}),
        };
        if path == "/metrics" {
            (axum::http::StatusCode::OK,"fixture_total 3\n").into_response()
        } else {
            axum::Json(output).into_response()
        }
    }));
    use axum::response::IntoResponse;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let upstream = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut state = apprise_mcp::testing::stub_state();
    state.service = AppriseService::new(
        AppriseClient::new(&AppriseConfig {
            url: url.clone(),
            token: String::new(),
            max_concurrent_requests: 1,
            max_response_bytes: 4096,
        })
        .unwrap(),
        url,
    );
    let (client_io, server_io) = tokio::io::duplex(128 * 1024);
    let server = apprise_mcp::mcp::rmcp_server(state);
    let task = tokio::spawn(async move {
        server
            .serve(server_io)
            .await
            .unwrap()
            .waiting()
            .await
            .unwrap()
    });
    let client = ().serve(client_io).await.unwrap();
    let key = json!({"key":"fixture"});
    let item = json!({"key":"fixture","id":ID});
    let confirmed = json!({"key":"fixture","id":ID,"confirm":true});
    let cases = [
        ("apprise", json!({"action":"notify","body":"fixture"})),
        ("apprise_help", json!({})),
        ("apprise_status", json!({})),
        ("apprise_health", json!({})),
        ("apprise_config_health", key.clone()),
        ("apprise_notify", json!({"key":"fixture","body":"fixture"})),
        (
            "apprise_notify_url",
            json!({"urls":["json://127.0.0.1:1"],"body":"fixture"}),
        ),
        ("apprise_details", json!({})),
        ("apprise_metrics", json!({})),
        ("apprise_configs", json!({})),
        ("apprise_destinations", key.clone()),
        ("apprise_config_auth", key.clone()),
        (
            "apprise_resolve",
            json!({"key":"fixture","urls":["json://127.0.0.1:1"]}),
        ),
        (
            "apprise_config_move",
            json!({"key":"fixture","to":"other","confirm":true}),
        ),
        (
            "apprise_config_delete",
            json!({"key":"fixture","confirm":true}),
        ),
        ("apprise_reminders", json!({})),
        ("apprise_reminder_list", key.clone()),
        ("apprise_reminder_preview", key.clone()),
        ("apprise_reminder_holidays", key.clone()),
        ("apprise_reminder_limits", key.clone()),
        (
            "apprise_reminder_set_limits",
            json!({"key":"fixture","reminders":3}),
        ),
        ("apprise_reminder_get", item.clone()),
        (
            "apprise_reminder_create",
            json!({"key":"fixture","fields":{"body":"fixture"}}),
        ),
        (
            "apprise_reminder_update",
            json!({"key":"fixture","id":ID,"fields":{"enabled":false}}),
        ),
        (
            "apprise_reminder_replace",
            json!({"key":"fixture","id":ID,"fields":{"when":{"at":"2027-01-01 10:00"}}}),
        ),
        ("apprise_reminder_delete", confirmed.clone()),
        (
            "apprise_reminder_skip",
            json!({"key":"fixture","id":ID,"occurrence":123}),
        ),
        ("apprise_reminder_test", confirmed),
        ("apprise_reminder_diagnostics", item),
    ];
    assert_eq!(
        cases.len(),
        client
            .list_tools(Default::default())
            .await
            .unwrap()
            .tools
            .len()
    );
    for (name, args) in cases {
        let response = client
            .call_tool(
                CallToolRequestParams::new(name).with_arguments(args.as_object().unwrap().clone()),
            )
            .await
            .unwrap();
        assert_ne!(response.is_error, Some(true), "{name}: {response:?}");
        let value = serde_json::to_value(response).unwrap();
        let text: Value =
            serde_json::from_str(value["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(
            value["structuredContent"], text,
            "{name} must retain existing object keys"
        );
        assert!(
            value["structuredContent"].get("unstructured").is_none(),
            "{name} unexpected fallback"
        );
    }
    client.cancel().await.unwrap();
    task.await.unwrap();
    upstream.abort();
}
