---
title: "How rapprise is built"
created: "2026-07-30"
updated: "2027-01-02"
---

# How rapprise is built

```text
MCP client / rapprise CLI
          |
          +-- stdio (local process trust)
          +-- HTTP :40050 (bearer/OAuth outside loopback)
          |
     AppriseService
          |
     AppriseClient
          |
 external Apprise API (default http://localhost:8000)
          |
 configured notification backends
```

| Part | What it does |
|---|---|
| `src/main.rs` | Reads the arguments and settings, and starts the right mode |
| `src/runtime.rs` | Sets up who is let in, and refuses to start when that isn't safe |
| `src/cli.rs` | The commands and their output, `setup` and `doctor` |
| `src/mcp/` | The tools, the prompt and the HTTP server |
| `src/app.rs` | The actual work |
| `src/apprise.rs` | The calls to Apprise |
| Apprise API | Destinations, tags, their passwords, schedules and sending |

rapprise sends `APPRISE_TOKEN` to Apprise. Apps send `APPRISE_MCP_TOKEN` to rapprise.
The addresses passed to `notify_url` can hold secrets. HTTP without a password or sign-in
only works on loopback, which is this computer.
