---
title: "Quickstart - rapprise"
created: "2026-07-30"
updated: "2027-01-02"
---

# Quickstart

Let Claude send you notifications through your Apprise server. It takes about 5
minutes.

## What you need

- An Apprise API server. If you have none, start one with
  `docker run --rm -p 8000:8000 caronc/apprise:latest`.
- [Node.js](https://nodejs.org/), which brings the `npx` command.
- [GitHub CLI 2.68+](https://cli.github.com), the `gh` command, on your `PATH`. It
  checks that the download is genuine. On Windows that is `gh.exe`.

No Node.js? See [the other ways to install rapprise](../README.md#install-it).

## 1. Say where Apprise is

Skip this if it runs at `http://localhost:8000`.

```bash
export APPRISE_URL=http://apprise.example.com:8000
export APPRISE_TOKEN=...   # only if your Apprise server asks for one
```

## 2. Save a destination in Apprise

Open your Apprise server in a browser, add where your messages should go, and save
it under a name such as `ops`.

## 3. Check that it works

```bash
npx -y @dinglebear/rapprise health
npx -y @dinglebear/rapprise notify "Deploy complete" --tag ops --type success
```

`--tag` is the name you saved it under. If nothing arrives, run
`npx -y @dinglebear/rapprise doctor`, which says what to fix. You can ignore its warnings
about a missing `config.toml` and about "apprise not found in PATH".

## 4. Connect Claude Code

```bash
claude mcp add apprise \
  -e APPRISE_URL="${APPRISE_URL:-http://localhost:8000}" \
  -- npx -y @dinglebear/rapprise mcp
```

If your Apprise server asks for a token, add `-e APPRISE_TOKEN="$APPRISE_TOKEN"` too.

Or put it in a project's `.mcp.json`:

```json
{
  "mcpServers": {
    "apprise": {
      "command": "npx",
      "args": ["-y", "@dinglebear/rapprise", "mcp"],
      "env": { "APPRISE_URL": "http://localhost:8000" }
    }
  }
}
```

Start Claude Code again and ask: "Use Apprise to tell me that the deployment is done."

## Share one server over the network

Do this if several apps should use the same rapprise. For apps on this computer only:

```bash
APPRISE_MCP_HOST=127.0.0.1 APPRISE_MCP_NO_AUTH=true npx -y @dinglebear/rapprise serve
curl -sf http://127.0.0.1:40050/health
```

Run the second command in another terminal. It should print `{"status":"ok"}`.

For other computers, you must set a password or a sign-in, and use an `https://`
address. See [who is let in](INVENTORY.md#authentication-decision-table). To run it in a
container, see [Run it with Docker](../README.md#run-it-with-docker).

## Try the plugin

From a copy of this repo, with [Rust](RUST.md) and `just` installed:

```bash
just build-plugin
claude --plugin-dir ./plugins/apprise
```

The plugins in `plugins/apprise/claude` and `plugins/apprise/codex` use the `rapprise`
command that is already on your `PATH`, so they need no build. None of them changes
your computer by itself. [More about the plugins](../README.md#use-the-plugin).
