![Rapprise](https://raw.githubusercontent.com/dinglebear-ai/rapprise/main/assets/brand/banner.png)

# rapprise

Lets your AI app send notifications to Slack, Discord, email, phones and more through Apprise.

[Apprise](https://github.com/caronc/apprise-api) is a small server you run yourself
that knows how to reach all those services.

Ask your assistant to "tell me on Discord when the backup is done". It can also
plan reminders and check that Apprise is up. You can send notifications by hand
with the `rapprise` command too.

rapprise is an MCP server: a program that gives an AI app new tools. MCP is the
standard that apps such as Claude and Codex use to talk to them.

You need an Apprise API server. rapprise does not replace it: Apprise keeps your
destinations and does the sending.

## Contents

- [Install it](#install-it)
- [Try it](#try-it)
- [Connect it to your AI app](#connect-it-to-your-ai-app)
- [What it can do](#what-it-can-do)
- [Use the command line](#use-the-command-line)
- [Settings](#settings)
- [Who can use it](#who-can-use-it)
- [Keep it safe](#keep-it-safe)
- [Run it with Docker](#run-it-with-docker)
- [When something goes wrong](#when-something-goes-wrong)
- [How it works](#how-it-works)
- [Work on the code](#work-on-the-code)
- [Names](#names)
- [Related servers](#related-servers)
- [More docs](#more-docs)
- [License](#license)

## Install it

Pick one way. If you have Node.js, `npx` is the quickest: it downloads rapprise
and runs it.

| Way | Command | Good for |
|---|---|---|
| npx | `npx -y @dinglebear/rapprise --help` | Trying it out, and AI apps on your own computer |
| Install script | [See the steps below](#use-the-install-script) | A computer without Node.js |
| Docker | `docker compose -f docker-compose.prod.yml up -d` | One server that several apps share. See [Run it with Docker](#run-it-with-docker) |
| From source | `cargo build --release` | Working on the code |
| Claude Code plugin | `just build-plugin && claude --plugin-dir ./plugins/apprise` | Trying the plugin from a copy of this repo. See [Use the plugin](#use-the-plugin) |

The ready-made downloads work on Linux (x64), Windows (x64) and Macs with Apple
Silicon.

npx and the install script need [GitHub CLI 2.68+](https://cli.github.com), the
`gh` command, on your `PATH`. They use it to check that the download really was
built by this project, and stop if it wasn't.

### Use the install script

You download the script, check it, and only then run it. Set `version` to
[the newest release](https://github.com/dinglebear-ai/rapprise/releases/latest).

```bash
version=v0.4.1
base="https://github.com/dinglebear-ai/rapprise/releases/download/${version}/rapprise-installer.sh"
curl -fsSLO "$base"
curl -fsSLO "$base.sha256"
curl -fsSLO "$base.sigstore.json"
# Linux
sha256sum --check rapprise-installer.sh.sha256
# macOS: use shasum -a 256 -c rapprise-installer.sh.sha256 instead
gh attestation verify rapprise-installer.sh \
  --repo dinglebear-ai/rapprise \
  --bundle rapprise-installer.sh.sigstore.json \
  --signer-workflow dinglebear-ai/rapprise/.github/workflows/release.yml \
  --source-ref "refs/tags/${version}" \
  --deny-self-hosted-runners
APPRISE_RMCP_VERSION="$version" bash rapprise-installer.sh
```

It puts `rapprise` in `~/.local/bin`. Set `INSTALL_DIR` to use another folder.

Very old releases were built when the repo was still called `jmagar/rapprise`. To
check one of those, use that name after `--repo` and in `--signer-workflow`.

### Build it from source

You need Rust 1.99.1 or newer.

```bash
git clone https://github.com/dinglebear-ai/rapprise
cd rapprise
cargo build --release
./target/release/rapprise --help
```

## Try it

### 1. Start Apprise

Skip this if you already have an Apprise API server.

```bash
docker run --rm -p 8000:8000 caronc/apprise:latest
```

rapprise looks for it at `http://localhost:8000`. If yours is somewhere else, say
where:

```bash
export APPRISE_URL=http://apprise.example.com:8000
```

If your Apprise server asks for a token, set that too:

```bash
export APPRISE_TOKEN=...
```

### 2. Check that it answers

```bash
npx -y @dinglebear/rapprise health --json
```

### 3. Send yourself a notification

First add a destination in Apprise's own web page and save it under a name, such
as `ops`. Apprise calls this a configuration. Then:

```bash
npx -y @dinglebear/rapprise notify "Hello from rapprise" --tag ops
```

## Connect it to your AI app

There are 2 ways to connect:

- **On the same computer (stdio).** The app starts rapprise itself and talks to it
  directly. This is the simplest way.
- **Over the network (HTTP).** You start rapprise once, and one or more apps
  connect to its address.

### Claude Code, on the same computer

```bash
claude mcp add apprise \
  -e APPRISE_URL=http://localhost:8000 \
  -- npx -y @dinglebear/rapprise mcp
```

Or put it in a project's `.mcp.json`:

```json
{
  "mcpServers": {
    "apprise": {
      "command": "npx",
      "args": ["-y", "@dinglebear/rapprise", "mcp"],
      "env": {
        "APPRISE_URL": "http://localhost:8000"
      }
    }
  }
}
```

### Claude Code, over the network

Start rapprise first. This version only answers apps on the same computer, and
needs no password:

```bash
APPRISE_MCP_HOST=127.0.0.1 APPRISE_MCP_NO_AUTH=true npx -y @dinglebear/rapprise serve
```

Check that it runs:

```bash
curl -sf http://127.0.0.1:40050/health
```

Then add it to `.mcp.json`. The `Authorization` line is only needed when you set
`APPRISE_MCP_TOKEN`, rapprise's own password:

```json
{
  "mcpServers": {
    "apprise": {
      "type": "http",
      "url": "http://127.0.0.1:40050/mcp",
      "headers": {
        "Authorization": "Bearer ${APPRISE_MCP_TOKEN}"
      }
    }
  }
}
```

To reach rapprise from other computers, first read
[Who can use it](#who-can-use-it).

### Codex

```toml
[mcp_servers.apprise]
command = "npx"
args = ["-y", "@dinglebear/rapprise", "mcp"]
env = { APPRISE_URL = "http://localhost:8000" }
```

### Labby

[Labby](https://github.com/dinglebear-ai/labby) puts all your MCP servers behind
one address. Start rapprise over HTTP and add its address to Labby as a server, or
let Labby start it on the same computer.

### Any other MCP app

```json
{
  "command": "rapprise",
  "args": ["mcp"],
  "env": {
    "APPRISE_URL": "http://localhost:8000"
  }
}
```

### Check the connection by hand

This asks a running server to check Apprise, the same way an AI app would:

```bash
curl -s -X POST http://127.0.0.1:40050/mcp \
  -H "Content-Type: application/json" \
  -H "Accept: application/json, text/event-stream" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"apprise","arguments":{"action":"health"}}}'
```

### Use the plugin

The plugin adds rapprise and a short guide for your agent in one step. There are 3:

- `plugins/apprise/claude`, for Claude Code. It starts the `rapprise` command, so
  install rapprise first and make sure it is on your `PATH`.
- `plugins/apprise/codex`, the same for Codex.
- `plugins/apprise`, the older one. It brings its own copy of rapprise, which you
  build first with `just build-plugin`.

To load one in Claude Code from a copy of this repo:

```bash
claude --plugin-dir plugins/apprise/claude
```

The plugins never change your computer by themselves. Put your Apprise address and
token in `~/.apprise/.env`, and never in the plugin's own files. Two commands help:

```bash
rapprise setup check     # look only: folder, settings file, password and port 40050
rapprise setup repair    # create ~/.apprise and write the current settings to its .env
```

`setup repair` replaces `~/.apprise/.env` with the main settings it finds. Extra
lines you added to that file, such as allowed hosts or limits, are lost, so keep a
copy. Both commands ask for `APPRISE_MCP_TOKEN`. An app that starts rapprise itself
doesn't need it, so there you can set `APPRISE_MCP_NO_AUTH=true` for the check.

## What it can do

rapprise has 28 tools. Each is named `apprise_` and then the word in the tables
below, such as `apprise_notify`.

### Send notifications

| Tool | What it does |
|---|---|
| `notify` | Sends a notification to the destinations you saved in Apprise |
| `notify_url` | Sends one notification to addresses you pass along, without saving them |

For example, `apprise_notify` with
`{"key":"ops","tag":"db","body":"Backup complete","type":"success"}` uses the
configuration saved as `ops`, and only the destinations in it that are tagged `db`.
Leave out `key` to use the Apprise server's own defaults.

`type` is one of these:

| Type | Use it for |
|---|---|
| `info` | News. This is what you get when you leave it out |
| `success` | Something worked |
| `warning` | Something needs a look, but it can wait |
| `failure` | Something is broken |

A good result means that Apprise accepted the message. It doesn't prove that the
message arrived.

### Look at Apprise

| Tool | What it does |
|---|---|
| `health` | Checks that Apprise is up |
| `config_health` | Checks it for one saved configuration |
| `details` | Lists the services Apprise can send to |
| `status` | Shows how long rapprise has been running, and its call counts |
| `help` | Shows a short guide |
| `metrics` | Shows Apprise's own numbers |
| `configs` | Lists the saved configurations |
| `config_auth` | Shows who may use a configuration |
| `destinations` | Lists the services and tags in a configuration, without their addresses |
| `resolve` | Checks whether addresses are well formed, without sending anything |

### Change saved configurations

| Tool | What it does |
|---|---|
| `config_move` | Renames a configuration |
| `config_delete` | Deletes a configuration, with its access rules and reminders |

### Plan reminders

| Tool | What it does |
|---|---|
| `reminders` | Lists all reminders |
| `reminder_list`, `reminder_get` | Lists the reminders of one configuration, or shows one |
| `reminder_create` | Plans a notification |
| `reminder_update` | Changes only the fields you pass |
| `reminder_replace` | Replaces the whole reminder. It needs `fields.when`, and fields you leave out may be cleared |
| `reminder_delete` | Deletes a reminder |
| `reminder_skip` | Skips one planned time |
| `reminder_test` | Sends the notification now, for real |
| `reminder_preview` | Shows when a schedule would run, without saving it |
| `reminder_holidays` | Lists countries, or the public holidays of one |
| `reminder_diagnostics` | Shows the next planned times of a reminder, and version details |
| `reminder_limits`, `reminder_set_limits` | Shows or changes how many reminders are allowed |

For example, a reminder on weekdays at 9:
`{"key":"ops","fields":{"body":"Check backup","when":{"cron":"0 0 9 * * Mon-Fri"}}}`.
Apprise keeps the schedule and sends the message, so it works when rapprise is off.

### Good to know

- `config_move`, `config_delete`, `reminder_delete` and `reminder_test` only run
  with `confirm: true`.
- Answers never include destination addresses, message texts or raw logs.
- If a list is too long to return, raise `APPRISE_MAX_RESPONSE_BYTES`.
- The tools follow [this version of the Apprise API](https://github.com/caronc/apprise-api/blob/d946c99b9f19b7bef3ed4bd35fa22a1f8baa5eda/swagger.yaml).
  An older Apprise server may not have all of it. `config_health` tells you whether
  a configuration can be used.
- Left out on purpose: Apprise's browser sign-in, QR codes, changing access rules,
  reading or uploading raw configurations, attachments, live logs, and a separate
  destination for a single reminder.
- The exact inputs of each tool are in the resource `apprise://schema/mcp-tool`.
- The prompt `send_alert` walks an agent through sending an urgent message.

### The older `apprise` tool

There is one more tool, `apprise`, that takes an `action`. Use it only if you
already depend on it.

| Action | What it does | Needs | Can also take |
|---|---|---|---|
| `notify` | Sends a notification | `body` | `tag`, `title`, `type` |
| `notify_url` | Sends one notification to addresses you pass along | `urls`, `body` | `title`, `type` |
| `health` | Checks that Apprise is up | | |
| `status` | Shows how rapprise is doing | | |
| `help` | Shows a short guide | | |

```json
{
  "name": "apprise",
  "arguments": {
    "action": "notify",
    "body": "Deployment succeeded",
    "tag": "ops",
    "title": "Deploy complete",
    "type": "success"
  }
}
```

Careful with `tag`: in this older tool, and on the command line, it is the name of
the saved configuration. In `apprise_notify` that is `key`, and `tag` picks
destinations inside it.

## Use the command line

```bash
rapprise health [--json]
rapprise notify <body> [--tag TAG] [--title T] [--type info|success|warning|failure] [--json]
rapprise notify-url <urls> <body> [--title T] [--type info|success|warning|failure] [--json]

rapprise serve                          # start the server on port 40050
rapprise serve mcp                      # the same as `serve`
rapprise mcp                            # for an app that starts rapprise itself (stdio)
rapprise doctor [--json]                # check your settings and the connection
rapprise setup check                    # look only: is everything in place?
rapprise setup repair                   # create the folder and write the settings file
rapprise setup install                  # copy rapprise into ~/.local/bin
rapprise setup plugin-hook [--no-repair]

rapprise help                           # or --help / -h
rapprise --version                      # or -V
```

Add `--json` to get the raw answer. `setup plugin-hook` copies rapprise into
`~/.local/bin`, runs the check, and repairs if that is needed.

Reminders and saved configurations have no commands. Use the tools for those.

## Settings

rapprise reads its settings from environment variables. To keep them in a file,
put them in `~/.apprise/.env`, or `/data/.env` in a container, one `NAME=value` per
line. A variable that is already set wins over that file.

Settings can also go in a `config.toml` in the folder you start rapprise from.
Environment variables and the `.env` file win over it. [The full list](docs/INVENTORY.md)
has the names to use there.

### Apprise

| Setting | Default | What it is |
|---|---|---|
| `APPRISE_URL` | `http://localhost:8000` | The address of your Apprise API server |
| `APPRISE_TOKEN` | empty | The token your Apprise server asks for, if any. Not the same as `APPRISE_MCP_TOKEN` |
| `APPRISE_MAX_CONCURRENT_REQUESTS` | `32` | How many calls to Apprise may run at once, from 1 to 1024 |
| `APPRISE_MAX_RESPONSE_BYTES` | `65536` | The longest answer to accept from Apprise, up to 4194304 bytes |
| `APPRISE_HOME` | `~/.apprise` or `/data` | The folder for settings, logs and sign-ins |

### The server

These matter when you run `rapprise serve`.

| Setting | Default | What it is |
|---|---|---|
| `APPRISE_MCP_HOST` | `0.0.0.0` | Where it listens. `0.0.0.0` is every network, `127.0.0.1` is only this computer |
| `APPRISE_MCP_PORT` | `40050` | The port it listens on |
| `APPRISE_MCP_TOKEN` | empty | The password apps must send to use rapprise |
| `APPRISE_MCP_NO_AUTH` | `false` | `true` turns the password check off. Only works when rapprise listens on this computer alone |
| `APPRISE_MCP_ALLOWED_HOSTS` | empty | The names or addresses other computers use to reach rapprise, separated by commas, such as `192.168.1.5,myserver`. Without it only `localhost` and the public address work |
| `APPRISE_MCP_ALLOWED_ORIGINS` | empty | Extra websites that may call rapprise from a browser, separated by commas |
| `RUST_LOG` | `info` for the server, `warn` otherwise | How much rapprise writes to its log |

### Sign-in with Google

These matter when you set `APPRISE_MCP_AUTH_MODE=oauth`.

| Setting | Default | What it is |
|---|---|---|
| `APPRISE_MCP_AUTH_MODE` | `bearer` | `oauth` turns on sign-in with Google |
| `APPRISE_MCP_PUBLIC_URL` | empty | The address people use to reach rapprise |
| `APPRISE_MCP_GOOGLE_CLIENT_ID` | empty | The client ID from Google |
| `APPRISE_MCP_GOOGLE_CLIENT_SECRET` | empty | The client secret from Google |
| `APPRISE_MCP_TOKEN_ENCRYPTION_KEY` | empty | Required. 64 hex digits: create them with `openssl rand -hex 32`, store them with your secrets and don't change them |
| `APPRISE_MCP_AUTH_ADMIN_EMAIL` | empty | The first Google account that may sign in |
| `APPRISE_MCP_AUTH_ALLOWED_EMAILS` | empty | More Google accounts that may sign in |
| `APPRISE_MCP_AUTH_ALLOWED_REDIRECT_URIS` | empty | Addresses an app may send people back to after signing in |
| `APPRISE_MCP_AUTH_SQLITE_PATH` | `auth.db` in the data folder | Where sign-ins are stored |
| `APPRISE_MCP_AUTH_KEY_PATH` | `auth-jwt.pem` in the data folder | The key that signs them |
| `APPRISE_MCP_DISABLE_STATIC_TOKEN_WITH_OAUTH` | `true` | With `true`, `APPRISE_MCP_TOKEN` doesn't work next to sign-in with Google |

How long a sign-in lasts and how many attempts are allowed can be changed too. Those
settings are in [the full list](docs/INVENTORY.md).

### npm package

You only need these to test the package itself.

| Setting | What it does |
|---|---|
| `APPRISE_RMCP_SKIP_DOWNLOAD=1` | Skips the download during install |
| `APPRISE_RMCP_VERSION` or `APPRISE_RMCP_BINARY_VERSION` | Picks the release to download |
| `APPRISE_RMCP_REPO` | Downloads from another GitHub repo |
| `APPRISE_RMCP_RELEASE_BASE_URL` | Downloads from another address |

## Who can use it

Anyone who can reach rapprise can send messages through your Apprise server, so
decide who that is:

| How you run it | Who gets in |
|---|---|
| `rapprise mcp` | The app that started it. It runs as you |
| `APPRISE_MCP_TOKEN` is set | Apps that send the header `Authorization: Bearer <token>` |
| `APPRISE_MCP_AUTH_MODE=oauth` | People who sign in with an allowed Google account |
| `APPRISE_MCP_NO_AUTH=true` and `APPRISE_MCP_HOST=127.0.0.1` | Any program on this computer, without a password |

rapprise won't start without a password or sign-in, not even on your own computer,
unless you set `APPRISE_MCP_NO_AUTH=true`. It refuses that setting when other
computers could reach it.

With a sign-in there are 2 permissions. `apprise:notify` is enough to send messages
and for `help`, `status`, `health`, `config_health` and `details`. Everything else
needs `apprise:admin`. `APPRISE_MCP_TOKEN` gives both.

## Keep it safe

- Keep tokens and passwords in environment variables, the `.env` file or your AI
  app's secret storage. Never pass them as input to a tool.
- Prefer `notify` to `notify_url`. The address of a destination often contains a
  password, and with `notify` it stays in Apprise. With `notify_url` it passes
  through your AI app, so only use addresses that hold no secret.
- Before you open rapprise to other computers, put a reverse proxy with TLS (an
  `https://` address) in front of it. Let the proxy pass `/mcp` and `/health`, and
  keep the headers that MCP uses. Sign-in with Google also needs the sign-in pages
  and `/mcp/.well-known/*`. Keep `/ready` and `/status` to yourself.

rapprise doesn't store destinations, try again after a failure, pass on webhooks
from other services, or keep several people's data apart.

## Run it with Docker

You need the files of this repo, Docker and a running Apprise server.

1. Copy `.env.example` to `.env`. Set `APPRISE_URL` and a long random
   `APPRISE_MCP_TOKEN`: `openssl rand -hex 32` makes one. Inside a container,
   `localhost` is the container itself, so use an address that other computers
   could use too.
2. Get the image and note the line that starts with `Digest:`.

   ```bash
   docker pull ghcr.io/dinglebear-ai/rapprise:latest
   ```

3. Put that digest in `.env`, so that you always run exactly this version:
   `APPRISE_MCP_IMAGE=ghcr.io/dinglebear-ai/rapprise@sha256:...`
4. Create the Docker network once, and the folder for its data. The container runs
   as user and group 1000, so they must be able to write to it.

   ```bash
   docker network create apprise-mcp
   mkdir -p ~/.apprise
   ```

5. Say where the container should listen. The two addresses under `ports` in
   `docker-compose.prod.yml` are only examples, and Docker can't start with them. Put
   your own there. For this computer only, use this one line:

   ```yaml
   ports:
     - "127.0.0.1:${APPRISE_MCP_HOST_PORT:-40050}:40050/tcp"
   ```

   To let other computers in, use this computer's own address instead of `127.0.0.1`.
   Also add that address to `APPRISE_MCP_ALLOWED_HOSTS` in `.env`, such as
   `192.168.1.5`, or rapprise refuses them.
6. Start it, and check it at the address you chose:

   ```bash
   docker compose -f docker-compose.prod.yml up -d
   curl -sf http://127.0.0.1:40050/health
   ```

In `.env`, `APPRISE_MCP_HOST_PORT` changes the port and `APPRISE_DATA_DIR` the data
folder.

`/health` says that rapprise runs. It doesn't check Apprise. Use `rapprise health`
or the `health` tool for that.

`docker compose up -d` builds the image from your copy of the code instead. It uses the
same `ports`.

To update later, `just rollout <image>` starts a new version and goes back to the old
one if it doesn't come up well. `just rollback` goes back by hand.

## When something goes wrong

Start with `rapprise doctor`. It checks your settings and the connection. Two of its
warnings can be ignored: a missing `config.toml`, because that file is optional, and
"apprise not found in PATH", because rapprise doesn't need a program of that name.

| What you see | Why | What to do |
|---|---|---|
| `APPRISE_MCP_TOKEN is required` | rapprise won't start without a password | Set `APPRISE_MCP_TOKEN`. For this computer only, set `APPRISE_MCP_HOST=127.0.0.1` and `APPRISE_MCP_NO_AUTH=true` |
| `APPRISE_MCP_NO_AUTH is only allowed when...` | It would be open to the network without a password | Set `APPRISE_MCP_HOST=127.0.0.1`, or use a password |
| `401` from `/mcp` | The password or sign-in is missing or wrong | Compare `APPRISE_MCP_TOKEN` with the header your app sends |
| `rapprise health` fails | Apprise can't be reached | Check `APPRISE_URL` and that the Apprise server runs |
| `notify` worked, but nothing arrives | Apprise has no destination under that name | Check the saved configuration in Apprise, or leave out `--tag` to use its defaults |
| `notify_url` fails | The address is wrong, or the service refused it | Try the address in Apprise itself |
| `Host header is not allowed` | You use a name or address that rapprise doesn't know | Add it to `APPRISE_MCP_ALLOWED_HOSTS` |
| Your app reports broken JSON | Something wrote log lines into the connection | Start rapprise directly with `rapprise mcp`, not through a script that prints text |
| npx stops with `provenance verification failed` | `gh` is missing or too old, or the download isn't genuine | Install GitHub CLI 2.68 or newer and try again |
| npx says that the program is missing | The download failed or was skipped | Install again, check `APPRISE_RMCP_VERSION`, or [build it from source](#build-it-from-source) |

## How it works

```text
MCP client / CLI
       |
       v
rapprise
       |
       +-- MCP shim: JSON args -> AppriseService -> structured result
       +-- CLI shim: argv -> AppriseService -> stdout
       |
       v
AppriseService
       |
       v
AppriseClient
       |
       v
Apprise API server
       |
       v
Notification backends
```

| Path | What is in it |
|---|---|
| `src/app.rs` | The actual work, and the call counts |
| `src/apprise.rs` | The calls to Apprise |
| `src/mcp/` | The MCP tools, prompt, addresses and permission checks |
| `src/cli.rs` | The commands, `doctor` and `setup` |
| `src/config.rs` | Settings and their defaults |
| `packages/apprise-rmcp/` | The npm package, which downloads the right program |

The server answers at these addresses:

| Address | What it is for |
|---|---|
| `/mcp` | AI apps connect here |
| `/health` | Says that rapprise runs. Never needs a password |
| `/ready`, `/status` | More about its state. They need the same password as `/mcp` |
| `/mcp/.well-known/*` and the sign-in pages | Only there with sign-in with Google |

Apprise keeps the destinations, tags and schedules. It also has its own web page and
web API, so rapprise adds neither.

## Work on the code

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
npm --prefix packages/apprise-rmcp run check
npm --prefix packages/apprise-rmcp test

bash tests/docs-contract.sh              # docs, versions and plugin rules
bash scripts/validate-plugin-layout.sh   # or: just validate-plugin
```

`just` has short names for most of these: `just check`, `just lint`, `just fmt`,
`just test`, `just release`, `just build-plugin`, `just docker-up` and `just health`.

The repo holds 2 Rust packages: `apprise-mcp`, which is the program, and `xtask`,
which holds helper commands.

### Files that change together

| What | Files | Must match |
|---|---|---|
| The program | `Cargo.toml`, `Cargo.lock` | The Git tag, the release files and the install scripts |
| npm package | `packages/apprise-rmcp/package.json`, `bin/rapprise.js`, `lib/platform.js`, `scripts/install.js` | The release tag and its files `rapprise-x86_64.tar.gz`, `rapprise-windows-x86_64.tar.gz` and `rapprise-macos-arm64.tar.gz` |
| GitHub release | `.github/workflows/*`, `scripts/install.sh`, `install.sh` | The version, program name, checksums and supported systems |
| Docker | `config/Dockerfile`, `docker-compose.yml`, `docker-compose.prod.yml` | Port `40050`, the check at `/health` and the settings file |
| MCP registry | `server.json` | The name `ai.dinglebear/rapprise`, the package and the version |
| Plugins | `plugins/apprise` | No hooks, and no `version` or `userConfig` in the older plugin's manifest |
| Docs | `README.md`, `docs/INVENTORY.md`, `docs/QUICKSTART.md` | The program name, port, actions and settings |

All versions change together. Release Please does that, so don't edit them by hand.
This README is copied into the npm package: run
`node packages/apprise-rmcp/scripts/sync-readme.js` after you change it.

## Names

The project has a few names, on purpose:

| What | Name |
|---|---|
| Repository | `dinglebear-ai/rapprise` |
| Command | `rapprise` |
| npm package | `@dinglebear/rapprise`, with the commands `rapprise` and `apprise-rmcp` |
| Rust package | `apprise-mcp` |
| MCP tools | `apprise_<name>` and the older `apprise` |
| MCP registry | `ai.dinglebear/rapprise` |
| Settings folder | `~/.apprise`, or `/data` in containers |
| Settings | `APPRISE_*`, `APPRISE_MCP_*`, and `APPRISE_RMCP_*` for the npm package |

## Related servers

More MCP servers from Dinglebear:

- [labby](https://github.com/dinglebear-ai/labby): puts all your MCP servers behind one address.
- [rgotify](https://github.com/dinglebear-ai/rgotify): sends push notifications through Gotify.
- [runifi](https://github.com/dinglebear-ai/runifi): looks after a UniFi network.
- [rtailscale](https://github.com/dinglebear-ai/rtailscale): manages the devices, users and keys of a Tailscale network.
- [unraid](https://github.com/dinglebear-ai/unraid): looks after an Unraid server.
- [rarcane](https://github.com/dinglebear-ai/rarcane): manages Docker containers through Arcane.
- [synapse](https://github.com/dinglebear-ai/synapse): looks after Docker and files on several computers over SSH.
- [yarr](https://github.com/dinglebear-ai/yarr): works with Sonarr, Radarr, Prowlarr, Plex and other media apps.
- [ytdl-rmcp](https://github.com/dinglebear-ai/rytdl): downloads videos and their details.
- [cortex](https://github.com/dinglebear-ai/cortex): collects and searches the logs of your computers.
- [axon](https://github.com/dinglebear-ai/axon): reads websites and searches what it found.
- [lumen](https://github.com/dinglebear-ai/lumen): searches code by meaning, on your own computer.
- [soma](https://github.com/dinglebear-ai/soma): the base for building servers like these.

## More docs

- [Quickstart](docs/QUICKSTART.md): from nothing to a first notification.
- [Full list](docs/INVENTORY.md): every setting, and what each way to install checks.
- [All docs](docs/README.md).
- [`server.json`](server.json): its entry in the MCP registry.

## License

The parts written by Dinglebear are licensed under [AGPL-3.0-only](LICENSE). If your
organization needs other terms, you can get a separate commercial license. Code from
others keeps its own license. See
[LICENSING.md](https://github.com/dinglebear-ai/rapprise/blob/main/LICENSING.md).
