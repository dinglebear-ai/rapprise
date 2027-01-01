use super::*;
use crate::{
    app::AppriseService, apprise::AppriseClient, config::AppriseConfig, testing::stub_state,
};
use axum::{
    Json, Router,
    http::Uri,
    routing::{get, patch, post},
};
use std::collections::HashSet;

const ID: &str = "00112233445566778899aabbccddeeff";
fn op(name: &str) -> &'static Operation {
    OPS.iter().find(|o| o.name == name).unwrap()
}

#[test]
fn catalog_is_typed_and_scoped() {
    let tools = super::super::schemas::tool_definitions();
    assert_eq!(tools.len(), 29);
    let mut seen = HashSet::new();
    for tool in &tools[1..] {
        let name = tool["name"].as_str().unwrap();
        assert!(seen.insert(name));
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object");
        assert_eq!(schema["additionalProperties"], false);
        assert!(!schema.to_string().contains("$ref"));
        assert!(schema["properties"].get("action").is_none());
        assert!(!(op(name).validate)(&json!({"action":"help"})));
        if name.contains("reminder") || name == "apprise_config_delete" {
            assert!(admin(name));
        }
    }
    assert!(!admin("apprise_notify"));
    assert!(tools.iter().any(
        |t| t["name"] == "apprise_notify" && t["inputSchema"]["properties"]["type"].is_object()
    ));
}

#[test]
fn invalid_inputs_never_reach_upstream() {
    for (name, args) in [
        ("apprise_notify", json!({"key":"..","body":"a"})),
        (
            "apprise_notify",
            json!({"key":"test","tag":false,"body":"a"}),
        ),
        ("apprise_notify", json!({"key":"test","tag":"","body":"a"})),
        ("apprise_notify", json!({"body":"a","type":"blue"})),
        ("apprise_notify_url", json!({"body":"a","urls":[]})),
        (
            "apprise_config_move",
            json!({"key":"ops","to":"a/b","confirm":true}),
        ),
        (
            "apprise_config_delete",
            json!({"key":"ops","confirm":false}),
        ),
        ("apprise_reminder_test", json!({"key":"ops","id":ID})),
        ("apprise_reminder_get", json!({"key":"ops","id":"preview"})),
        (
            "apprise_reminder_replace",
            json!({"key":"ops","id":ID,"fields":{"name":"foo"}}),
        ),
        (
            "apprise_reminder_create",
            json!({"key":"ops","fields":{"when":{"unknown":true}}}),
        ),
        ("apprise_reminder_set_limits", json!({"key":"ops"})),
        ("apprise_reminder_list", json!({"key":"ops","start":100})),
    ] {
        assert!(prepare(op(name), &args).is_err(), "{name}");
    }
}

#[test]
fn projections_hide_upstream_destinations_and_logs() {
    for (name, raw) in [
        ("apprise_configs", json!([{"key":"ops","user":"private"}])),
        (
            "apprise_config_auth",
            json!({"mode":"assigned","username":"private"}),
        ),
        (
            "apprise_destinations",
            json!({"urls":[{"url":"private","service_name":"test","template":{"a":"private"}}]}),
        ),
        (
            "apprise_resolve",
            json!({"urls":[{"valid":true,"fields":{"password":"private"}}]}),
        ),
        (
            "apprise_reminder_get",
            json!({"reminder":{"id":ID,"urls":["private"],"attach":["private"],"body":"private","template":{"a":"private"}}}),
        ),
        ("apprise_notify_url", json!({"log":"private"})),
        (
            "apprise_reminder_diagnostics",
            json!({"diagnostics":{"upcoming":[1],"config":{"user":"private"}}}),
        ),
    ] {
        assert!(
            !output::project(name, 200, &raw.to_string())
                .unwrap()
                .to_string()
                .contains("private")
        );
    }
    assert_eq!(
        output::project(
            "apprise_metrics",
            200,
            "# HELP test\na{service=\"private\"} 42\n"
        )
        .unwrap()["samples"][0],
        json!({"metric":"a","value":42.0})
    );
    assert!(output::project("apprise_config_auth", 200, "<html>login</html>").is_err());
}

#[test]
fn mutation_routes_strip_controls_and_preserve_nulls() {
    let args = json!({"key":"ops","id":ID,"confirm":true});
    let (path, data) = prepare(op("apprise_reminder_test"), &args).unwrap();
    assert_eq!(path, ["reminder", "ops", ID, "test"]);
    assert_eq!(data, json!({}));
    let args = json!({"key":"ops","reminders":null});
    assert_eq!(
        prepare(op("apprise_reminder_set_limits"), &args).unwrap().1,
        json!({"reminders":null})
    );
    let args = json!({"key":"ops","id":ID,"fields":{"body":"hello","when":{"at":"2027-01-15 12:00","every":{"unit":"days"}}}});
    let (path, data) = prepare(op("apprise_reminder_create"), &args).unwrap();
    assert_eq!(path, ["reminder", "ops"]);
    assert_eq!(data["id"], ID);
    assert_eq!(data["when"]["every"]["unit"], "days");
}

#[tokio::test]
async fn local_contract_key_tag_query_privacy_patch_and_error() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/api", listener.local_addr().unwrap());
    let router = Router::new()
        .route(
            "/api/notify/ops",
            post(|Json(body): Json<Value>| async move {
                assert_eq!(body, json!({"tag":"db","body":"hello","format":"markdown"}));
                Json(json!({"log":"hidden"}))
            }),
        )
        .route(
            "/api/reminder/ops",
            get(|uri: Uri| async move {
                let query = uri.query().unwrap();
                for expected in ["privacy=1", "start=1", "end=2", "disabled=show"] {
                    assert!(query.split('&').any(|q| q == expected));
                }
                Json(json!({"reminders":[{"id":ID,"next":2,"urls":["hidden"]}]}))
            }),
        )
        .route(
            "/api/reminder/ops/{id}",
            patch(|Json(body): Json<Value>| async move {
                assert_eq!(body, json!({"enabled":false}));
                Json(json!({"reminder":{"id":ID,"enabled":false}}))
            }),
        )
        .route(
            "/api/cfg",
            get(|| async { (axum::http::StatusCode::FORBIDDEN, "hidden") }),
        );
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let mut state = stub_state();
    let client = AppriseClient::new(&AppriseConfig {
        url: url.clone(),
        token: String::new(),
        max_concurrent_requests: 2,
        max_response_bytes: 1024,
    })
    .unwrap();
    state.service = AppriseService::new(client, url);
    assert_eq!(
        execute(
            &state,
            "apprise_notify",
            json!({"key":"ops","body":"hello","tag":"db","format":"markdown"})
        )
        .await
        .unwrap(),
        json!({"ok":true,"status":200})
    );
    assert_eq!(
        execute(
            &state,
            "apprise_reminder_list",
            json!({"key":"ops","start":1,"end":2,"disabled":"show"})
        )
        .await
        .unwrap(),
        json!({"reminders":[{"id":ID,"next":2}]})
    );
    assert_eq!(
        execute(
            &state,
            "apprise_reminder_update",
            json!({"key":"ops","id":ID,"fields":{"enabled":false}})
        )
        .await
        .unwrap()["reminder"]["enabled"],
        false
    );
    let error = execute(&state, "apprise_configs", json!({}))
        .await
        .unwrap_err();
    assert!(!error.to_string().contains("hidden"));
    assert!(!error.is_validation());
    server.abort();
}

#[test]
fn unscheduled_reminders_are_not_reported_as_scheduled() {
    let raw = json!({"reminder":{"id":ID,"next":null},"warning":"private"});
    let result = output::project("apprise_reminder_create", 202, &raw.to_string()).unwrap();
    assert_eq!(result["status"], 202);
    assert!(
        result["warning"]
            .as_str()
            .unwrap()
            .contains("no future notification")
    );
    assert!(!result.to_string().contains("private"));
    let spec = operation_schema(op("apprise_reminder_replace"));
    assert_eq!(spec["properties"]["fields"]["required"], json!(["when"]));
}

#[test]
fn review_contract_regressions() {
    assert_eq!(
        prepare(op("apprise_details"), &json!({"all":true}))
            .unwrap()
            .1,
        json!({"all":"yes"})
    );
    assert_eq!(
        prepare(op("apprise_details"), &json!({"all":false}))
            .unwrap()
            .1,
        json!({"all":"no"})
    );
    assert!(
        prepare(
            op("apprise_reminder_create"),
            &json!({"key":"ops","fields":{"when":{"at":"2027-01-01"}}})
        )
        .is_err()
    );
    assert_eq!(
        operation_schema(op("apprise_reminder_create"))["properties"]["fields"]["required"],
        json!(["body"])
    );
    assert!(
        prepare(
            op("apprise_reminder_set_limits"),
            &json!({"key":"ops","reminders":0})
        )
        .is_err()
    );
    assert_eq!(
        output::project("apprise_destinations", 204, "").unwrap(),
        json!({"tags":[],"services":[]})
    );
    assert!(output::project("apprise_notify", 200, r#"{"error":"private error"}"#).is_err());
}
