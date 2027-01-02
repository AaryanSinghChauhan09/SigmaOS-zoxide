# SigmaOS-zoxide

Frecency-based directory jumper — tracks visited directories and ranks them for fast jumping, inspired by zoxide.

**Status:** Stable · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `directory_jumper`
- **Depends on:** none declared
- **Test evidence:** `cargo test --offline (8 tests)`
- **Next milestone:** Interactive fzf picker

## Overview

Frecency-based directory jumper for SigmaOS — tracks visited
directories and ranks them so `z <query>` jumps to the most likely
match. Inspired by zoxide, a staple of Arch and SigmaOS setups.

- **Category:** System
- **Engine:** cli
- **Language:** Rust

## Commands

```sh
sigmaos-zoxide add <dir>            Record a directory visit
sigmaos-zoxide query <terms...>     Print matching dirs, best first
sigmaos-zoxide query --jump <terms> Print only the best match
sigmaos-zoxide list                 List all tracked dirs by rank
sigmaos-zoxide remove <dir>         Forget a tracked directory
sigmaos-zoxide init <bash|zsh|fish> Print shell hook snippet
```

## How it works

- Every `add` records `count` + `last_access` per directory in a plain
  text database (`$ZOXIDE_DB`, else
  `$XDG_DATA_HOME/zoxide/db.zo`, else `~/.local/share/zoxide/db.zo`).
- Ranking is frecency: `count / (hours_since_last + 2)^1.5` — recent,
  frequently visited directories win.
- `query` matches all terms case-insensitively against the full path.
- `init` emits a shell snippet that hooks prompt tracking and defines
  a `z()` function which `cd`s to the best match.

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

Part of the SigmaOS multi-repository component ecosystem.

## What's next

- Declared next milestone: Interactive fzf picker
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-sigma-sh](https://github.com/AaryanSinghChauhan09/SigmaOS-sigma-sh) - SigmaOS shell
- [SigmaOS-process-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-process-manager) - Process management
- [SigmaOS-menu](https://github.com/AaryanSinghChauhan09/SigmaOS-menu) - Application launcher

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-zoxide)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
