# Apprise for Claude Code

This plugin lets Claude Code send notifications through your Apprise server.

1. Install the `rapprise` command and make sure it is on your `PATH`. Use the official
   release, or build it yourself with `cargo build --release`. The plugin starts it with
   `rapprise mcp`.
2. Set `APPRISE_URL`, and `APPRISE_TOKEN` if your Apprise server asks for one, as
   environment variables or in `~/.apprise/.env`. Never put them in the plugin's own
   files.

The plugin installs nothing and runs nothing by itself.

This folder is a complete Agent Plugin 1.0 package. If your app can't load plugins, copy
the entry from `mcp.json` into its settings, next to the servers that are already there.
