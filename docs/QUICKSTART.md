---
title: "apprise-rmcp Quickstart"
created: "2026-07-30"
updated: "2026-07-30"
---

# apprise-rmcp quickstart

Prerequisites are an Apprise API server plus Rust 1.99.1+ for source builds or
Node.js plus GitHub CLI 2.68+ for the verified npm launcher. Windows users must
have `gh.exe` on `PATH`. `APPRISE_URL` is optional and defaults to
`http://localhost:8000`.

```bash
git clone https://github.com/dinglebear-ai/rapprise
cd rapprise
cargo build --release
./target/release/rapprise health --json
./target/release/rapprise notify "Deploy complete" --tag ops --type success
```

For another upstream, set `APPRISE_URL`; set `APPRISE_TOKEN` only if it is
protected.

## Stdio MCP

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

Stdio uses the local process boundary and ignores HTTP MCP auth settings.

## HTTP MCP

```bash
APPRISE_MCP_HOST=127.0.0.1 APPRISE_MCP_NO_AUTH=true ./target/release/rapprise serve
curl -sf http://127.0.0.1:40050/health
```

Any non-loopback deployment requires bearer or OAuth auth and TLS. See the
[auth table](INVENTORY.md#authentication-decision-table).

## Agent plugins

The plugin is bundled stdio, not a service deployer:

```bash
just build-plugin
claude plugin install ./plugins/apprise
```

Portable Claude and Codex packages are in `plugins/apprise/claude` and `plugins/apprise/codex`, with Agent Plugins 1.0 and native manifests. They use the installed `rapprise mcp` binary on PATH and shared skills. On platforms without release assets, build locally and place the binary on PATH.

The plugin ships no Claude Code hooks — nothing runs automatically on session
start. Configure upstream values in process env or
`${APPRISE_HOME:-~/.apprise}/.env`, then verify once by hand:

```bash
rapprise setup check    # read-only audit
rapprise setup repair   # idempotent fix-up
```
