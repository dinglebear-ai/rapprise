use super::*;

fn only(v: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|k| v.get(*k).map(|val| (k.to_string(), val.clone())))
            .collect(),
    )
}
fn reminder(v: &Value) -> Value {
    only(
        v,
        &[
            "id",
            "key",
            "name",
            "enabled",
            "owner",
            "type",
            "format",
            "tag",
            "when",
            "start",
            "until",
            "count",
            "next",
            "created",
            "updated",
            "runs",
            "occurrences",
            "skip",
            "series",
            "occurrence",
            "language",
        ],
    )
}

pub(super) fn project(name: &str, status: u16, text: &str) -> Result<Value, ToolError> {
    if name == "apprise_destinations" && status == 204 {
        return Ok(json!({"tags":[],"services":[]}));
    }
    if matches!(
        name,
        "apprise_notify"
            | "apprise_notify_url"
            | "apprise_reminder_test"
            | "apprise_reminder_delete"
            | "apprise_config_move"
            | "apprise_config_delete"
    ) {
        let upstream_error = serde_json::from_str::<Value>(text)
            .ok()
            .is_some_and(|v| v.get("error").is_some_and(|e| !e.is_null()));
        if text.trim_start().starts_with('<') || upstream_error {
            return Err(ToolError::InvalidResponse);
        }
        return Ok(json!({"ok":true,"status":status}));
    }
    if name == "apprise_metrics" {
        let samples = text
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let (metric, rest) = l.split_once(['{', ' '])?;
                let value = rest
                    .rsplit_once('}')
                    .map_or(rest, |(_, v)| v)
                    .split_whitespace()
                    .next()?
                    .parse::<f64>()
                    .ok()?;
                Some(json!({"metric":metric,"value":value}))
            })
            .collect::<Vec<_>>();
        if samples.is_empty() {
            return Err(ToolError::InvalidResponse);
        }
        return Ok(json!({"samples":samples}));
    }
    if matches!(name, "apprise_health" | "apprise_config_health") && text.trim() == "OK" {
        return Ok(json!({"status":"OK"}));
    }
    let v: Value = serde_json::from_str(text).map_err(|_| ToolError::InvalidResponse)?;
    let rows = |value: &Value, transform: fn(&Value) -> Value| {
        value
            .as_array()
            .map(|a| Value::Array(a.iter().map(transform).collect()))
            .ok_or(ToolError::InvalidResponse)
    };
    let value = match name {
        "apprise_configs" => {
            json!({"configs":rows(&v,|c|if c.is_string(){json!({"key":c})}else{only(c,&["key","access"])})?})
        }
        "apprise_config_auth" => only(&v, &["mode", "access"]),
        "apprise_details" => {
            json!({"version":v["version"],"schemas":rows(&v["schemas"],|s|only(s,&["service_name","protocols","secure_protocols","enabled"]))?})
        }
        "apprise_destinations" => {
            json!({"tags":v["tags"],"services":rows(&v["urls"],|s|only(s,&["service_name","enabled","retry","optional","tags","id"]))?})
        }
        "apprise_resolve" => {
            json!({"results":rows(&v["urls"],|s|only(s,&["service","valid","id","missing"]))?})
        }
        "apprise_reminder_list" | "apprise_reminders" => {
            json!({"reminders":rows(&v["reminders"],reminder)?})
        }
        "apprise_reminder_preview" => only(&v, &["next", "nudges_ignored"]),
        "apprise_reminder_holidays" => only(&v, &["holidays", "countries"]),
        "apprise_reminder_limits" | "apprise_reminder_set_limits" => only(&v, &["limits", "rules"]),
        "apprise_reminder_diagnostics" => only(
            &v["diagnostics"],
            &["format", "copied", "versions", "upcoming"],
        ),
        "apprise_health" | "apprise_config_health" => only(
            &v,
            &[
                "status",
                "degraded",
                "stateful_enabled",
                "stateless_enabled",
                "config_lock",
                "attach_lock",
                "reminders_enabled",
                "scheduler_running",
                "privilege",
                "max_attachments",
                "attach_size",
                "reminder_urls_max",
            ],
        ),
        _ => json!({"reminder":reminder(&v["reminder"])}),
    };
    if value.as_object().is_none_or(|o| o.is_empty())
        || value["reminder"].as_object().is_some_and(|o| o.is_empty())
    {
        return Err(ToolError::InvalidResponse);
    }
    if status == 202 && value.get("reminder").is_some() {
        return Ok(
            json!({"reminder":value["reminder"], "status":202, "warning":"Saved, but no future notification is scheduled."}),
        );
    }
    Ok(value)
}
