# rapprise docs

rapprise lets AI apps send notifications through your Apprise server. Start with the
[README](../README.md) or the quickstart.

| Page | What is in it |
|---|---|
| [Quickstart](QUICKSTART.md) | From nothing to a first notification |
| [Full list](INVENTORY.md) | Every setting, who is let in, and what each way to install checks |
| [How it is built](stack/ARCH.md) | The parts, and what each one does |
| [What it is built with](stack/TECH.md) | The main libraries |
| [What you need](stack/PRE-REQS.md) | To run it and to work on it |
| [Set up Rust](RUST.md) | What you need to build it |
| [Changelog](../CHANGELOG.md) | What changed in each release |

The command is `rapprise` and the npm package is `@dinglebear/rapprise`. The server
listens on port `40050`, and looks for Apprise at `http://localhost:8000` unless you
say otherwise.
