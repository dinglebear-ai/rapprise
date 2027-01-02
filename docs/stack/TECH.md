---
title: "What rapprise is built with"
created: "2026-07-30"
updated: "2027-01-02"
---

# What rapprise is built with

- Rust/Tokio: one program for the commands, stdio and HTTP.
- rmcp 3.17.1: the MCP protocol, with its tools, prompts and connections.
- Axum/tower-http 0.7: HTTP addresses, size limits, CORS and logging.
- reqwest 0.13/rustls: the calls to Apprise.
- serde/TOML/dotenvy: `config.toml` and the `.env` file.
- labby-auth 2.11.0: the password check and sign-in with Google.
- npm launcher: downloads the program that fits your computer and starts it.

rapprise stores no destinations. Apprise does that.
