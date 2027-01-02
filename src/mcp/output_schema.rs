//! Output descriptors share the same projections as the wire response.
use serde_json::{Value, json};

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":true})
}

fn array(items: Value) -> Value {
    json!({"type":"array","items":items})
}

fn string() -> Value {
    json!({"type":"string"})
}
fn integer() -> Value {
    json!({"type":"integer"})
}
fn boolean() -> Value {
    json!({"type":"boolean"})
}
fn nullable(schema: Value) -> Value {
    json!({"anyOf":[schema,{"type":"null"}]})
}

fn fallback() -> Value {
    json!({"type":"object","properties":{"unstructured":{"description":"Unexpected upstream response shape; original JSON is retained without claiming it matches the typed fields."}},"required":["unstructured"],"additionalProperties":false})
}

fn union(mut variants: Vec<Value>) -> Value {
    variants.push(fallback());
    json!({"type":"object","anyOf":variants})
}

// Keep legacy text payloads unchanged. The object-only MCP structured result
// uses a named list wrapper for upstream arrays, or explicit unstructured
// fallback rather than asserting types the upstream response did not satisfy.
pub(super) fn structured(name: &str, value: &Value) -> Value {
    let candidate = if value.is_object() {
        value.clone()
    } else if value.is_array() {
        match list_key(name) {
            Some(key) => json!({key: value}),
            None => json!({"unstructured":value}),
        }
    } else {
        json!({"unstructured":value})
    };
    if conforms(&schema(name), &candidate) {
        candidate
    } else {
        json!({"unstructured":value})
    }
}

// All schemas below use only this small audited JSON Schema subset. This
// check prevents unvalidated upstream data from contradicting advertised
// types, without altering the pre-existing text response or doing network I/O.
fn conforms(schema: &Value, value: &Value) -> bool {
    if let Some(kind) = schema["type"].as_str() {
        let valid = match kind {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
            "number" => value.is_number(),
            "boolean" => value.is_boolean(),
            "null" => value.is_null(),
            _ => false,
        };
        if !valid {
            return false;
        }
    }
    if let Some(variants) = schema["anyOf"].as_array()
        && !variants.iter().any(|s| conforms(s, value))
    {
        return false;
    }
    if let Some(obj) = value.as_object() {
        if let Some(required) = schema["required"].as_array()
            && !required
                .iter()
                .all(|k| k.as_str().is_some_and(|key| obj.contains_key(key)))
        {
            return false;
        }
        let properties = schema["properties"].as_object();
        for (key, item) in obj {
            if let Some(prop) = properties.and_then(|p| p.get(key)) {
                if !conforms(prop, item) {
                    return false;
                }
            } else if schema["additionalProperties"] == false {
                return false;
            }
        }
    }
    if let Some(items) = value.as_array()
        && let Some(item_schema) = schema.get("items")
        && !items.iter().all(|item| conforms(item_schema, item))
    {
        return false;
    }
    true
}
fn list_key(_name: &str) -> Option<&'static str> {
    None
}

fn status() -> Value {
    object(
        json!({
            "status":string(),
            "server":object(json!({"version":string(),"uptime_secs":integer(),"pid":integer(),"data_dir":string()}),&["version","uptime_secs","pid","data_dir"]),
            "config":object(json!({"host":string(),"port":integer(),"server_name":string()}),&["host","port","server_name"]),
            "counters":object(json!({"requests_total":integer(),"errors_total":integer(),"upstream_calls":integer(),"upstream_errors":integer()}),&["requests_total","errors_total","upstream_calls","upstream_errors"]),
            "upstream":object(json!({"url":string()}),&["url"])
        }),
        &["status", "server", "counters", "upstream"],
    )
}
fn ack() -> Value {
    object(
        json!({"ok":boolean(),"status":integer()}),
        &["ok", "status"],
    )
}
fn health() -> Value {
    object(
        json!({"status":string(),"degraded":boolean(),"stateful_enabled":boolean(),"stateless_enabled":boolean(),"config_lock":boolean(),"attach_lock":boolean(),"reminders_enabled":boolean(),"scheduler_running":boolean(),"privilege":string(),"max_attachments":integer(),"attach_size":integer(),"reminder_urls_max":integer()}),
        &[],
    )
}
fn when() -> Value {
    object(
        json!({"tz":string(),"at":string(),"cron":string(),"isc":boolean(),"drift":integer(),
        "holiday":{"type":"object"},"every":{"type":"object"}}),
        &[],
    )
}
fn reminder() -> Value {
    object(
        json!({"id":string(),"key":string(),"name":nullable(string()),"enabled":boolean(),
        "owner":nullable(string()),"type":string(),"format":string(),"tag":nullable(string()),"when":when(),
        "start":nullable(string()),"until":nullable(string()),"count":nullable(integer()),"next":nullable(integer()),
        "created":integer(),"updated":integer(),"runs":integer(),"occurrences":integer(),"skip":array(integer()),
        "series":nullable(string()),"occurrence":nullable(integer()),"language":nullable(string())}),
        &[],
    )
}
fn reminder_result() -> Value {
    object(
        json!({"reminder":reminder(),"status":integer(),"warning":string()}),
        &["reminder"],
    )
}
fn known(name: &str) -> Value {
    match name {
        "apprise_help" => object(
            json!({"help":string(),"tools":array(string())}),
            &["help", "tools"],
        ),
        "apprise_status" => status(),
        "apprise_health" | "apprise_config_health" => health(),
        "apprise_notify"
        | "apprise_notify_url"
        | "apprise_reminder_test"
        | "apprise_reminder_delete"
        | "apprise_config_move"
        | "apprise_config_delete" => ack(),
        "apprise_metrics" => object(
            json!({"samples":array(object(json!({"metric":string(),"value":nullable(json!({"type":"number"}))}),&["metric","value"]))}),
            &["samples"],
        ),
        "apprise_configs" => object(
            json!({"configs":array(object(json!({"key":string(),"access":string()}),&[]))}),
            &["configs"],
        ),
        "apprise_config_auth" => object(json!({"mode":string(),"access":string()}), &[]),
        "apprise_details" => object(
            json!({"version":nullable(string()),"schemas":array(object(json!({"service_name":string(),"protocols":array(string()),"secure_protocols":array(string()),"enabled":boolean()}),&[]))}),
            &["version", "schemas"],
        ),
        "apprise_destinations" => object(
            json!({"tags":nullable(array(string())),"services":array(object(json!({"service_name":string(),"enabled":boolean(),"retry":integer(),"optional":boolean(),"tags":array(string()),"id":string()}),&[]))}),
            &["tags", "services"],
        ),
        "apprise_resolve" => object(
            json!({"results":array(object(json!({"service":string(),"valid":boolean(),"id":string(),"missing":array(string())}),&[]))}),
            &["results"],
        ),
        "apprise_reminders" | "apprise_reminder_list" => {
            object(json!({"reminders":array(reminder())}), &["reminders"])
        }
        "apprise_reminder_preview" => object(
            json!({"next":array(integer()),"nudges_ignored":boolean()}),
            &[],
        ),
        "apprise_reminder_holidays" => object(
            json!({"holidays":array(object(json!({"date":string(),"name":string()}),&[])),"countries":array(object(json!({"code":string(),"name":string()}),&[]))}),
            &[],
        ),
        "apprise_reminder_limits" | "apprise_reminder_set_limits" => object(
            json!({"limits":object(json!({"reminders":nullable(integer()),"attach_size":nullable(integer())}),&[]),"rules":{"type":"object"}}),
            &[],
        ),
        "apprise_reminder_diagnostics" => object(
            json!({"format":string(),"copied":boolean(),"versions":{"type":"object"},"upcoming":array(integer())}),
            &[],
        ),
        "apprise_reminder_get"
        | "apprise_reminder_create"
        | "apprise_reminder_update"
        | "apprise_reminder_replace"
        | "apprise_reminder_skip" => reminder_result(),
        _ => fallback(),
    }
}

pub(super) fn schema(name: &str) -> Value {
    if name == "apprise" {
        let notify = object(
            json!({"ok":boolean(),"delivered":boolean(),"response":string(),"body_truncation_warning":string()}),
            &[],
        );
        let help = object(json!({"help":string()}), &["help"]);
        union(vec![health(), notify, status(), help])
    } else {
        union(vec![known(name)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unexpected_upstream_shapes_are_explicit_not_mislabeled() {
        let raw = json!({"reminder":{"next":"unexpected text"}});
        let structured = structured("apprise_reminder_create", &raw);
        assert_eq!(structured, json!({"unstructured":raw}));
        assert!(conforms(&schema("apprise_reminder_create"), &structured));
        assert!(!conforms(&schema("apprise_reminder_create"), &raw));
    }
}
