---
title: "Full list - rapprise"
created: "2026-07-30"
updated: "2027-01-02"
---

# Full list

Every name, setting and rule of rapprise in one place. The [README](../README.md)
explains how to use it.

## Names and addresses

| What | Name |
|---|---|
| Repository | `dinglebear-ai/rapprise` |
| npm package | `@dinglebear/rapprise` |
| Rust package and service | `apprise-mcp` |
| Command | `rapprise` |
| MCP tools | 28 tools named `apprise_<name>`, and the older `apprise` |
| Prompt | `send_alert` |
| Addresses | `POST /mcp`, `GET /health`, `GET /ready` and `GET /status` on port `40050` |
| Where it looks for Apprise | `http://localhost:8000` |
| MCP registry | `ai.dinglebear/rapprise` |

## Actions of the older `apprise` tool

The 28 separate tools are in the [README](../README.md#what-it-can-do).

| Action | Needs | Can also take | What it does |
|---|---|---|---|
| `notify` | `body` | `tag`, `title`, `type` | Sends to the saved configuration named in `tag`, or to the server's defaults without it |
| `notify_url` | `urls`, `body` | `title`, `type` | Sends to the addresses you pass along |
| `health` | | | Checks that Apprise is up |
| `status` | | | Shows how rapprise is doing |
| `help` | | | Shows a short guide |

When Apprise answers in JSON, you get that JSON. Any other good answer comes back as
text. Don't count on a wrapper such as `{"ok":true,"response":...}`.

## Settings

Environment variables win over the `.env` file, and that wins over `config.toml`. Keep
secrets in environment variables or in `${APPRISE_HOME:-~/.apprise}/.env` (`/data/.env`
in containers).

| In `config.toml` | Environment variable | Default | Secret | Used for | Notes |
|---|---|---|---:|---|---|
| `apprise.url` | `APPRISE_URL` | `http://localhost:8000` | no | all | |
| `apprise.token` | `APPRISE_TOKEN` | empty | yes | all | sent to Apprise |
| `mcp.host` | `APPRISE_MCP_HOST` | `0.0.0.0` | no | HTTP | |
| `mcp.port` | `APPRISE_MCP_PORT` | `40050` | no | HTTP | |
| `mcp.server_name` | none | `apprise-mcp` | no | all | |
| `mcp.no_auth` | `APPRISE_MCP_NO_AUTH` | false | no | HTTP | only on loopback (this computer) |
| `mcp.api_token` | `APPRISE_MCP_TOKEN` | empty | yes | password | |
| `mcp.allowed_hosts` | `APPRISE_MCP_ALLOWED_HOSTS` | empty | no | HTTP | |
| `mcp.allowed_origins` | `APPRISE_MCP_ALLOWED_ORIGINS` | empty | no | HTTP | |
| `mcp.auth.mode` | `APPRISE_MCP_AUTH_MODE` | bearer | no | HTTP | bearer/oauth |
| `mcp.auth.public_url` | `APPRISE_MCP_PUBLIC_URL` | empty | no | sign-in | required |
| `mcp.auth.google_client_id` | `APPRISE_MCP_GOOGLE_CLIENT_ID` | empty | yes | sign-in | required |
| `mcp.auth.google_client_secret` | `APPRISE_MCP_GOOGLE_CLIENT_SECRET` | empty | yes | sign-in | required |
| `mcp.auth.token_encryption_key` | `APPRISE_MCP_TOKEN_ENCRYPTION_KEY` | empty | yes | sign-in | required |
| `mcp.auth.admin_email` | `APPRISE_MCP_AUTH_ADMIN_EMAIL` | empty | personal | sign-in | required |
| `mcp.auth.allowed_client_redirect_uris` | `APPRISE_MCP_AUTH_ALLOWED_REDIRECT_URIS` | empty | no | sign-in | |
| `mcp.auth.sqlite_path` | `APPRISE_MCP_AUTH_SQLITE_PATH` | data-dir `auth.db` | no | sign-in | |
| `mcp.auth.key_path` | `APPRISE_MCP_AUTH_KEY_PATH` | data-dir `auth-jwt.pem` | yes | sign-in | |
| `mcp.auth.allowed_emails` | `APPRISE_MCP_AUTH_ALLOWED_EMAILS` | empty | personal | sign-in | |
| `mcp.auth.access_token_ttl_secs` | `APPRISE_MCP_AUTH_ACCESS_TOKEN_TTL_SECS` | 3600 | no | sign-in | |
| `mcp.auth.refresh_token_ttl_secs` | `APPRISE_MCP_AUTH_REFRESH_TOKEN_TTL_SECS` | 2592000 | no | sign-in | |
| `mcp.auth.auth_code_ttl_secs` | `APPRISE_MCP_AUTH_CODE_TTL_SECS` | 300 | no | sign-in | |
| `mcp.auth.register_rpm` | `APPRISE_MCP_AUTH_REGISTER_REQUESTS_PER_MINUTE` | 10 | no | sign-in | |
| `mcp.auth.authorize_rpm` | `APPRISE_MCP_AUTH_AUTHORIZE_REQUESTS_PER_MINUTE` | 60 | no | sign-in | |
| `mcp.auth.max_pending_oauth_states` | `APPRISE_MCP_AUTH_MAX_PENDING_OAUTH_STATES` | 1024 | no | sign-in | |
| `mcp.auth.disable_static_token_with_oauth` | `APPRISE_MCP_DISABLE_STATIC_TOKEN_WITH_OAUTH` | true | no | sign-in | |
| `apprise.max_concurrent_requests` | `APPRISE_MAX_CONCURRENT_REQUESTS` | 32, range 1..=1024 | no | all | |
| `apprise.max_response_bytes` | `APPRISE_MAX_RESPONSE_BYTES` | 65536, range 1..=4194304 bytes | no | all | |

- `APPRISE_MCP_DISABLE_HTTP_AUTH` is an older name for `APPRISE_MCP_NO_AUTH`.
- `APPRISE_HOME` is the data folder when you run rapprise yourself. With Docker Compose,
  `APPRISE_DATA_DIR` is the folder on your computer that the container sees as `/data`.
- `APPRISE_MCP_HOST_PORT` is the port Docker Compose opens, `40050` unless you change it.
- `APPRISE_MCP_BIND_ADDRESS` is the address it opens that port on, `127.0.0.1` (this
  computer only) unless you change it.
- `RUST_LOG` is `info` for the server and `warn` for everything else.

<a id="authentication-decision-table"></a>

## Who is let in

| How it runs | Settings | What happens |
|---|---|---|
| stdio | any | These settings don't count. Only the app that started rapprise can use it |
| HTTP, this computer only | `no_auth=true` | Anyone on this computer gets in |
| HTTP, open to others | `no_auth=true` | It must not start |
| HTTP | a password (`bearer` with a token) | Callers must send exactly that token |
| HTTP | `bearer` without a token | It must not start, unless `no_auth=true` on this computer only |
| HTTP | sign-in with Google (`oauth`) | Callers must sign in. The address, Google client and admin settings are required |
| HTTP | `oauth`, with `disable_static_token_with_oauth=true` | The token must not work as a way around the sign-in |

Over a network, TLS at the reverse proxy is required. A proxy doesn't replace these
rules.

## Ways to install it

| Way | Works on | What is checked |
|---|---|---|
| From source | Anywhere Rust runs | You build it yourself and can read the code |
| npm or npx | Linux x86_64, Windows x86_64, macOS arm64 | SHA-256 and where it was built |
| `scripts/install.sh` | Linux x86_64, Windows x86_64 (in a Unix shell such as Git Bash), macOS arm64 | SHA-256 and where it was built |
| Older plugin, `plugins/apprise` | The computer you build it on | Build it with `just build-plugin`. stdio only |
| Plugins in `plugins/apprise/claude` and `plugins/apprise/codex` | Anywhere rapprise runs | They use the `rapprise` command on your `PATH` |
| Container | Linux | Use a fixed version or digest |

Each release comes with proof of where it was built, which can be checked offline. The
installers compare the download with it, and need GitHub CLI 2.68+ to do so.

## Versions

The Rust package, npm package, registry entry, `server.json`, release manifest, Git tag
and release files always have the same version. Release Please changes them together.

## Sign-in and libraries

The sign-in library, labby-auth, signs with EdDSA and checks tokens with AWS-LC. It no
longer uses the RustCrypto RSA library, so the exception for its known problem is gone.
If you use sign-in with Google, leave the limits on attempts in place, allow only the
accounts and return addresses you need, and watch for failed sign-ins.

The first start with this version replaces the old RSA key with a new Ed25519 key, so
everyone has to sign in again. Back up the sign-in database and key files before you
upgrade.

Sign-in with Google also needs `APPRISE_MCP_TOKEN_ENCRYPTION_KEY` (32 random bytes as
64 hex characters). Set it with your other secrets before you upgrade, and keep it with
the backup of the database.

The main libraries are RMCP 3.17.1, reqwest 0.13.6, dirs 7, TOML 1.2.3 and
tower-http 0.7.1. Schemars stays at 1.2.1, because labby-auth needs exactly that
version.
