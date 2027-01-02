//! A single catalog binds each operation to its schema, runtime decoder,
//! scope and fixed upstream path. No caller-controlled HTTP routes.
mod inputs;
mod output;
#[cfg(test)]
mod tests;

use super::{
    AppState,
    tools::{HELP_TEXT, ToolError},
};
use inputs::*;
use reqwest::Method;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

struct Operation {
    name: &'static str,
    description: &'static str,
    method: Method,
    route: &'static str,
    admin: bool,
    schema: fn() -> Value,
    validate: fn(&Value) -> bool,
}

fn schema<T: JsonSchema>() -> Value {
    let mut settings = schemars::generate::SchemaSettings::draft2020_12();
    settings.inline_subschemas = true;
    let schema = settings.into_generator().into_root_schema_for::<T>();
    let mut value = Value::from(schema);
    if let Some(map) = value.as_object_mut() {
        map.remove("$schema");
        map.remove("title");
        // Empty request structs must still have an explicit closed object shape.
        map.entry("properties").or_insert_with(|| json!({}));
        map.entry("required").or_insert_with(|| json!([]));
        if let Some(props) = map.get_mut("properties").and_then(Value::as_object_mut) {
            for name in ["key", "id", "tag", "body"] {
                if let Some(prop) = props.get_mut(name) {
                    prop["type"] = json!("string");
                    prop["minLength"] = json!(1);
                }
            }
            if let Some(confirm) = props.get_mut("confirm") {
                confirm["const"] = json!(true);
            }
            if let Some(id) = props.get_mut("id") {
                id["pattern"] = json!("^[0-9a-f]{32}$");
            }
            if let Some(key) = props.get_mut("key") {
                key["description"] = json!(
                    "Saved configuration ID, up to 128 UTF-8 bytes: letters, digits, _ or -."
                );
            }
            if let Some(body) = props.get_mut("body") {
                body["description"] =
                    json!("Nonempty notification body, at most 8000 UTF-8 bytes.");
            }
            if let Some(urls) = props.get_mut("urls") {
                urls["minItems"] = json!(1);
                urls["maxItems"] = json!(100);
            }
        }
    }
    value
}
fn operation_schema(op: &Operation) -> Value {
    let mut schema = (op.schema)();
    if op.name == "apprise_reminder_create" {
        let fields = &mut schema["properties"]["fields"];
        fields["required"] = json!(["body"]);
        fields["properties"]["body"]["type"] = json!("string");
        fields["properties"]["body"]["minLength"] = json!(1);
    }
    if op.name == "apprise_reminder_replace" {
        let fields = &mut schema["properties"]["fields"];
        fields["required"] = json!(["when"]);
        fields["properties"]["when"]["type"] = json!("object");
    }
    schema
}

fn validate<T: DeserializeOwned>(args: &Value) -> bool {
    T::deserialize(args).is_ok()
}

macro_rules! op {
    ($name:literal, $ty:ty, $admin:literal, $method:ident, $route:literal, $desc:literal) => {
        Operation {
            name: concat!("apprise_", $name),
            description: $desc,
            method: Method::$method,
            route: $route,
            admin: $admin,
            schema: schema::<$ty>,
            validate: validate::<$ty>,
        }
    };
}
static OPS: &[Operation] = &[
    op!(
        "help",
        Empty,
        false,
        GET,
        "",
        "Show guidance on notification tools."
    ),
    op!(
        "status",
        Empty,
        false,
        GET,
        "",
        "Read local server uptime and counters."
    ),
    op!(
        "health",
        Empty,
        false,
        GET,
        "status",
        "Read upstream health."
    ),
    op!(
        "config_health",
        Key,
        false,
        GET,
        "status/:key",
        "Check health with one configuration's access policy."
    ),
    op!(
        "notify",
        Notify,
        false,
        POST,
        "notify",
        "Send a notification. Use key to select a saved configuration and tag to filter its destinations. Without key uses server defaults."
    ),
    op!(
        "notify_url",
        Direct,
        false,
        POST,
        "notify",
        "Send a one-off notification to explicit non-secret URLs."
    ),
    op!(
        "details",
        Details,
        false,
        GET,
        "details",
        "Discover supported notification services and URL protocols."
    ),
    op!(
        "metrics",
        Empty,
        true,
        GET,
        "metrics",
        "Read numeric Prometheus samples without labels."
    ),
    op!(
        "configs",
        Empty,
        true,
        GET,
        "cfg",
        "List saved configuration IDs and access modes."
    ),
    op!(
        "destinations",
        Destinations,
        true,
        GET,
        "json/urls/:key",
        "List configured services and tags without destination URLs."
    ),
    op!(
        "config_auth",
        Key,
        true,
        GET,
        "auth/:key",
        "Read configuration access mode, without credentials."
    ),
    op!(
        "resolve",
        Resolve,
        true,
        POST,
        "resolve/:key",
        "Validate non-secret destination URLs without sending or returning URL contents."
    ),
    op!(
        "config_move",
        Move,
        true,
        POST,
        "move/:key",
        "Rename a configuration; requires confirm=true."
    ),
    op!(
        "config_delete",
        Delete,
        true,
        POST,
        "del/:key",
        "Delete a configuration including associated access and reminders; requires confirm=true."
    ),
    op!(
        "reminders",
        Empty,
        true,
        GET,
        "reminders",
        "List reminders across configurations without message content."
    ),
    op!(
        "reminder_list",
        List,
        true,
        GET,
        "reminder/:key",
        "List reminders for a configuration, optionally within a time window."
    ),
    op!(
        "reminder_preview",
        Preview,
        true,
        GET,
        "reminder/:key/preview",
        "Preview schedule timestamps without saving or sending."
    ),
    op!(
        "reminder_holidays",
        Holidays,
        true,
        GET,
        "reminder/:key/holidays",
        "List countries or public holidays by country."
    ),
    op!(
        "reminder_limits",
        Key,
        true,
        GET,
        "reminder/:key/limits",
        "Read reminder quotas, usage and scheduling rules."
    ),
    op!(
        "reminder_set_limits",
        Limits,
        true,
        POST,
        "reminder/:key/limits",
        "Change reminder or attachment quotas. Explicit null restores a default."
    ),
    op!(
        "reminder_get",
        Item,
        true,
        GET,
        "reminder/:key/:id",
        "Read schedule metadata for one reminder."
    ),
    op!(
        "reminder_create",
        Create,
        true,
        POST,
        "reminder/:key",
        "Schedule a notification using configured destinations."
    ),
    op!(
        "reminder_update",
        Edit,
        true,
        PATCH,
        "reminder/:key/:id",
        "Change only supplied reminder fields."
    ),
    op!(
        "reminder_replace",
        Edit,
        true,
        PUT,
        "reminder/:key/:id",
        "Replace a reminder, including fields.when. Omitted fields may be cleared."
    ),
    op!(
        "reminder_delete",
        ConfirmedItem,
        true,
        DELETE,
        "reminder/:key/:id",
        "Delete one reminder; requires confirm=true."
    ),
    op!(
        "reminder_skip",
        Skip,
        true,
        POST,
        "reminder/:key/:id/skip",
        "Skip one future occurrence by Unix timestamp."
    ),
    op!(
        "reminder_test",
        ConfirmedItem,
        true,
        POST,
        "reminder/:key/:id/test",
        "Send a real test notification now; requires confirm=true."
    ),
    op!(
        "reminder_diagnostics",
        Item,
        true,
        GET,
        "reminder/:key/:id/diagnostics",
        "Show upcoming timestamps and version information without message contents."
    ),
];

pub(super) fn definitions() -> impl Iterator<Item = Value> {
    OPS.iter().map(|op| {
        // Access scope is independent of read-only semantics: resolve is a
        // POST preview/validation with no persistent change, while reminder
        // test is a real send and all reminder edits are writes.
        let read_only = op.method == Method::GET || op.name == "apprise_resolve";
        let additive = matches!(
            op.name,
            "apprise_notify"
                | "apprise_notify_url"
                | "apprise_reminder_create"
                | "apprise_reminder_test"
        );
        json!({
            "name": op.name,
            "description": op.description,
            "inputSchema": operation_schema(op),
            "outputSchema": super::output_schema::schema(op.name),
            "annotations": {"readOnlyHint": read_only, "destructiveHint": !read_only && !additive}
        })
    })
}
pub(super) fn admin(name: &str) -> bool {
    OPS.iter().any(|op| op.name == name && op.admin)
}

fn valid_key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
}
fn valid_id(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn prepare<'a>(op: &Operation, args: &'a Value) -> Result<(Vec<&'a str>, Value), ToolError> {
    let invalid = ToolError::InvalidFields;
    if !args.is_object() || !(op.validate)(args) {
        return Err(invalid);
    }
    for (field, valid) in [
        ("key", valid_key as fn(&str) -> bool),
        ("to", valid_key),
        ("id", valid_id),
    ] {
        if let Some(v) = args.get(field)
            && !v.as_str().is_some_and(valid)
        {
            return Err(invalid);
        }
    }
    if args.get("confirm").is_some_and(|v| v != true)
        || args.get("urls").is_some_and(|v| {
            !v.as_array().is_some_and(|a| {
                !a.is_empty()
                    && a.iter()
                        .all(|s| s.as_str().is_some_and(|u| !u.trim().is_empty()))
            })
        })
        || args
            .get("tag")
            .is_some_and(|v| !v.as_str().is_some_and(|s| !s.trim().is_empty()))
        || args
            .get("body")
            .is_some_and(|v| !v.as_str().is_some_and(|s| !s.trim().is_empty()))
    {
        return Err(invalid);
    }
    if args
        .get("urls")
        .is_some_and(|v| v.as_array().is_some_and(|a| a.len() > 100))
    {
        return Err(invalid);
    }
    let mut path = Vec::new();
    let mut data = args.clone();
    let obj = data.as_object_mut().ok_or(ToolError::InvalidFields)?;
    obj.remove("confirm");
    for segment in op.route.split('/') {
        if let Some(field) = segment.strip_prefix(':') {
            path.push(args[field].as_str().ok_or(ToolError::InvalidFields)?);
            obj.remove(field);
        } else {
            path.push(segment)
        }
    }
    match op.name {
        "apprise_notify" if obj.remove("key").is_some() => {
            path.push(args["key"].as_str().ok_or(ToolError::InvalidFields)?)
        }
        "apprise_details" => {
            if let Some(all) = obj.remove("all").and_then(|v| v.as_bool()) {
                obj.insert("all".into(), json!(if all { "yes" } else { "no" }));
            }
        }
        "apprise_reminder_list" if obj.contains_key("start") != obj.contains_key("end") => {
            return Err(invalid);
        }
        "apprise_reminder_set_limits"
            if obj.is_empty() || obj.get("reminders") == Some(&json!(0)) =>
        {
            return Err(invalid);
        }
        "apprise_reminder_create" | "apprise_reminder_update" | "apprise_reminder_replace" => {
            let fields = args["fields"].as_object().ok_or(ToolError::InvalidFields)?;
            if op.name == "apprise_reminder_create"
                && !fields
                    .get("body")
                    .and_then(Value::as_str)
                    .is_some_and(|body| !body.trim().is_empty())
            {
                return Err(invalid);
            }
            if fields.is_empty()
                || (op.method == Method::PUT && !args["fields"]["when"].is_object())
            {
                return Err(invalid);
            }
            obj.remove("fields");
            obj.extend(fields.clone());
        }
        _ => {}
    }
    if op.method == Method::GET {
        obj.retain(|_, v| !v.is_null());
    }
    if op.route == "notify"
        && data["body"]
            .as_str()
            .is_some_and(|s| s.len() > crate::token_limit::MAX_BODY_BYTES)
    {
        return Err(invalid);
    }
    Ok((path, data))
}

pub(super) async fn execute(state: &AppState, name: &str, args: Value) -> Result<Value, ToolError> {
    let op = OPS
        .iter()
        .find(|op| op.name == name)
        .ok_or_else(|| ToolError::UnknownTool(name.into()))?;
    let (path, data) = prepare(op, &args)?;
    match name {
        "apprise_help" => {
            return Ok(
                json!({"help": HELP_TEXT,"tools":OPS.iter().map(|op|op.name).collect::<Vec<_>>()}),
            );
        }
        "apprise_status" => return Ok(state.service.status()),
        _ => {}
    }
    let private = matches!(path[0], "reminder" | "reminders" | "json");
    let (status, text) = state
        .service
        .request(op.method.clone(), &path, &data, private)
        .await?;
    output::project(name, status, &text)
}
