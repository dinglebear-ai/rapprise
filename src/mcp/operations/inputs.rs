//! Deserialize for validation but forward the original JSON so explicit nulls
//! (e.g. reset a limit) stay distinct from absent fields (keep a limit).
#![allow(dead_code)]
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Empty {}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Key {
    key: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Details {
    all: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Destinations {
    key: String,
    tag: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Resolve {
    key: String,
    urls: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Move {
    key: String,
    to: String,
    confirm: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Delete {
    key: String,
    confirm: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Info,
    Success,
    Warning,
    Failure,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Format {
    Text,
    Markdown,
    Html,
    #[serde(rename = "")]
    Raw,
}
type Template = BTreeMap<String, String>;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Notify {
    /// Saved configuration ID. Omit for server defaults.
    key: Option<String>,
    /// Filter destinations inside the configuration.
    tag: Option<String>,
    body: String,
    title: Option<String>,
    r#type: Option<Kind>,
    format: Option<Format>,
    template: Option<Template>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Direct {
    /// Non-secret destination URLs only. Prefer preconfigured destinations.
    urls: Vec<String>,
    tag: Option<String>,
    body: String,
    title: Option<String>,
    r#type: Option<Kind>,
    format: Option<Format>,
    template: Option<Template>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Unit {
    Seconds,
    Minutes,
    Hours,
    Days,
    Weeks,
    Months,
    Years,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Every {
    unit: Unit,
    interval: Option<u16>,
    months: Option<Vec<u8>>,
    days: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Holiday {
    country: String,
    region: Option<String>,
    name: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct When {
    /// IANA timezone.
    tz: Option<String>,
    /// Local date and time, e.g. 2027-03-10 09:00.
    at: Option<String>,
    cron: Option<String>,
    /// Interpret cron as five-field crontab.
    isc: Option<bool>,
    holiday: Option<Holiday>,
    every: Option<Every>,
    drift: Option<i32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Nudge {
    offset: i32,
    title: Option<String>,
    body: Option<String>,
    r#type: Option<Kind>,
    tag: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Fields {
    name: Option<String>,
    enabled: Option<bool>,
    title: Option<String>,
    body: Option<String>,
    r#type: Option<Kind>,
    format: Option<Format>,
    tag: Option<String>,
    template: Option<Template>,
    when: Option<When>,
    start: Option<String>,
    until: Option<String>,
    count: Option<u32>,
    skip: Option<Vec<u64>>,
    series: Option<String>,
    occurrence: Option<u64>,
    nudges: Option<Vec<Nudge>>,
    language: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Create {
    key: String,
    /// Optional caller-selected ID: 32 lowercase hex characters, for idempotent retries.
    id: Option<String>,
    fields: Fields,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    key: String,
    id: String,
    fields: Fields,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Item {
    key: String,
    id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ConfirmedItem {
    key: String,
    id: String,
    confirm: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Skip {
    key: String,
    id: String,
    occurrence: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct List {
    key: String,
    /// Unix timestamp. Both start and end are required to filter.
    start: Option<u64>,
    end: Option<u64>,
    disabled: Option<Disabled>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Disabled {
    Show,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Limits {
    key: String,
    /// Null resets this override.
    reminders: Option<u32>,
    attach_size: Option<u64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Holidays {
    key: String,
    country: Option<String>,
    region: Option<String>,
    year: Option<u16>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Preview {
    key: String,
    at: Option<String>,
    cron: Option<String>,
    drift: Option<i32>,
    every: Option<Unit>,
    interval: Option<u16>,
    id: Option<String>,
    nudges: Option<String>,
    months: Option<String>,
    days: Option<String>,
    holiday: Option<String>,
    country: Option<String>,
    region: Option<String>,
    tz: Option<String>,
    isc: Option<bool>,
    start: Option<String>,
    until: Option<String>,
    count: Option<u32>,
    limit: Option<u8>,
}
