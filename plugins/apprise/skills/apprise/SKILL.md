---
name: apprise
description: >
  Send notifications, discover configured destinations, and manage reminders
  through the rapprise MCP tools or CLI. Use when the user asks to notify,
  send an alert, inspect Apprise services, or schedule a notification.
---

# Apprise — Universal Notifications

Prefer the typed MCP tools below. Discover their input schemas via
`tools/list` or `apprise://schema/mcp-tool`. Never include credentials
in tool arguments: use configured destinations or the operator's secret store.

## Notify

- `apprise_notify`: required `body`, optional `key` (configuration ID),
  `tag` (destination filter), `title`, `type`, `format`, `template`.
  Omit the key for server defaults. Use a key and tag together to choose
  destinations from the saved configuration.
- `apprise_notify_url`: required non-secret `urls` array and `body`;
  same optional title, type, format, tag and template.
- `apprise_health`, `apprise_config_health`, `apprise_status`,
  `apprise_details`, `apprise_help`: health, discovery and guidance.

Example: `apprise_notify({"key":"ops","tag":"backups","body":"Backup complete","type":"success"})`.

Notification type: info, success, warning, failure. Format: text, markdown,
html or empty string for raw content. HTTP success means the server accepted
the request; do not claim confirmed delivery.

## Administration

Requires the admin scope (notify scope is insufficient):

- `apprise_configs`, `apprise_destinations`, `apprise_config_auth`,
  `apprise_metrics`, `apprise_resolve`: inspect metadata or validate
  non-secret destination URLs without returning secrets.
- `apprise_config_move`, `apprise_config_delete`: configuration changes,
  requiring explicit `confirm:true`.
- `apprise_reminders`, `apprise_reminder_list`,
  `apprise_reminder_get`, `apprise_reminder_preview`,
  `apprise_reminder_holidays`, `apprise_reminder_diagnostics`,
  `apprise_reminder_limits`: inspect schedules and availability.
- `apprise_reminder_create`, `apprise_reminder_update`,
  `apprise_reminder_replace`, `apprise_reminder_skip`,
  `apprise_reminder_set_limits`: manage schedules and quotas.
  Create takes key, optional ID and fields containing a message body.
  Replace requires fields.when and may clear omitted values.
- `apprise_reminder_delete`, `apprise_reminder_test`: require
  `confirm:true`; test sends a real notification.

Use the schemas rather than inventing fields or upstream routes. Do not
claim access to raw credentials, config files, or attachments.

## Legacy MCP and CLI fallback

The legacy `apprise` dispatcher still accepts action=notify, notify_url,
health, status or help. **Legacy `tag` selects the configuration ID, not a
destination filter.** Legacy `notify_url` takes a URL string. Prefer the typed
tools to disambiguate these meanings.

The CLI supports the legacy notification operations; run `rapprise --help`
to discover available commands. Use only non-secret values in command
arguments. Example:

```sh
rapprise notify "Backup complete" --tag ops --type success
rapprise health
```

Configuration: APPRISE_URL, APPRISE_TOKEN for upstream, APPRISE_MCP_TOKEN
for MCP static auth. OAuth requires APPRISE_MCP_TOKEN_ENCRYPTION_KEY
alongside the configured Google OAuth credentials; keep the encryption key
in the persistent secrets store.
