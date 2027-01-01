---
title: "Technology Choices"
created: "2026-07-30"
updated: "2026-07-30"
---

# Technology choices

- Rust/Tokio: native `rapprise` for CLI, stdio, and HTTP.
- rmcp 3.17.1: MCP schemas, prompts, lifecycle, and transports.
- Axum/tower-http 0.7: HTTP routing, limits, CORS, and tracing.
- reqwest 0.13/rustls: outbound Apprise API calls.
- serde/TOML/dotenvy: config and canonical data-directory env.
- labby-auth 2.11.0: bearer and Google OAuth/JWT for HTTP MCP.
- npm launcher: downloads and launches matching native assets.

This application does not ingest syslog, index logs, or own notification
destinations; the upstream Apprise API owns destination configuration.
