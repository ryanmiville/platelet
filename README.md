# RyMi Notes

Rust editor core + SwiftUI macOS shell for a fast floating Vim-first note app.

## Layout

- `PROJECT_PLAN.md` phased product/engineering plan
- `macos/` Swift package for app shell (floating panel, hotkey, editor UI)
- `rust-core/` Rust crate for editor state, Vim mode state, and FFI skeleton

## Current State

- Scaffold only
- Swift shell wired to mock editor bridge
- Rust core + C ABI skeleton in place

## Quick Start

```bash
make rust-build
```

```bash
make run
```

```bash
make validate
```

## Current Integration

- Swift app links to `rust-core/target/debug/librymi_notes_core.dylib`
- Mode changes (`Esc`, `i`, `v`, `V`) route through Rust core
- Buffer text is synced from UI to Rust on each text change

## Debugging

- Set `RYMI_TRACE_KEYS=1` before running app to log key -> Rust operations.

## Vim Oracle Loop

- Run differential parity checks against real Neovim:

```bash
cargo run --manifest-path rust-core/Cargo.toml --features oracle-neovim --bin vim_oracle -- rust-core/oracle_cases
```

- Case files live in `rust-core/oracle_cases/*.json`.
- Each case runs against both Rust engine and Neovim, then compares final text/mode/cursor/selection.
