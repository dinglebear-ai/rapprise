---
title: "What you need"
created: "2026-07-30"
updated: "2027-01-02"
---

# What you need

To run it:

- An Apprise API server that rapprise can reach. It looks at `http://localhost:8000`
  unless you set `APPRISE_URL`.
- To use rapprise over a network: a password or sign-in, and a reverse proxy that adds
  TLS (an `https://` address).

To work on the code:

- Rust 1.99.1 or newer, with Cargo, rustfmt and Clippy
- Node.js, for the tests of the npm package
- `jq`, for the checks of the JSON files
- Docker, only to try the container
