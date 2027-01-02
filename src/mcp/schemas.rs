use serde_json::{Value, json};

pub(super) const APPRISE_ACTIONS: &[&str] = &["notify", "notify_url", "health", "status", "help"];

pub(super) fn tool_definitions() -> Vec<Value> {
    let mut tools = vec![json!({
        "name": "apprise",
        "description": "Legacy mixed-operation Apprise dispatcher. Prefer individual apprise_* tools for scoped inputs and operation-specific safety hints.",
        "annotations": {"readOnlyHint": false, "destructiveHint": true},
        "outputSchema": super::output_schema::schema("apprise"),
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "description": "Operation to perform.",
                    "enum": APPRISE_ACTIONS
                },
                "body": {
                    "type": "string",
                    "description": "Notification body/message text (required for notify and notify_url)."
                },
                "tag": {
                    "type": "string",
                    "description": "Legacy configuration ID, not a delivery filter. Use apprise_notify for separate key and tag."
                },
                "title": {
                    "type": "string",
                    "description": "Notification title (optional)."
                },
                "type": {
                    "type": "string",
                    "description": "Notification type.",
                    "enum": ["info", "success", "warning", "failure"]
                },
                "urls": {
                    "type": "string",
                    "description": "Apprise URL schema string for stateless notify_url. Prefer the typed apprise_notify_url with non-secret destinations."
                }
            },
            "required": ["action"]
        }
    })];
    tools.extend(super::operations::definitions());
    tools
}
