# Vim Headless Port Overview

## North Star

Build a **headless, reusable Vim engine** that is as close as possible to Zed's Vim implementation, while staying host-agnostic for apps like `rymi-notes`.

- Primary goal: **semantic parity** with real Vim behavior (validated against Neovim).
- Architectural goal: **code and module structure close to Zed**, copying line-for-line where possible.
- Practical constraint: Zed's Vim crate is intentionally coupled to Zed (`gpui`, `editor`, `workspace`, command palette, clipboard system). We must deviate where coupling prevents direct reuse.

In short: **copy-first, adapt-only-when-necessary**.

## Current State

The core has been extracted and modularized.

### Crate layout

- `rust-core/crates/vim-headless-core` -> headless engine (source of truth)
- `rust-core` (`rymi-notes-core`) -> thin FFI wrapper for Swift bridge
- `rust-core/src/bin/vim_oracle.rs` -> Neovim differential oracle runner

### `vim-headless-core` module layout

- `lib.rs` -> core types/state wiring, undo/redo, FFI-facing types
- `key_dispatch.rs` -> keypress dispatch/state transitions
- `motion.rs` -> normal motions (`h/j/k/l/w/b/e/0/$/gg/G`)
- `normal_ops.rs` -> delete/change/yank/paste operations
- `insert_ops.rs` -> insert/append/open-line entry points
- `visual.rs` -> visual char/line operations
- `repeat.rs` -> `.` repeat tracking/replay
- `registers.rs` -> register storage and read/write semantics
- `char_classifier.rs` -> Zed-style character classification model
- `word_targets.rs` -> word-motion target helpers
- `text_primitives.rs` -> cursor/line/offset primitives

### Behavior coverage now

- Modes: normal, insert, visual char, visual line
- Core operators/motions: `d/c/y` + major motions and counts
- Put/paste: `p`/`P` with charwise + linewise behavior
- Repeat: `.` for delete/paste and insert-origin changes (`i/a/A/o/O/cw/cc/C`)
- Registers:
  - unnamed (`"`)
  - yank register (`0`)
  - numbered delete registers (`1..9`)
  - named registers (`a-z`) + append (`A-Z`)
  - black-hole (`_`) for writes

## Testing Strategy (High-Signal Fast Loops)

This project intentionally uses tight feedback loops:

1. **Unit tests** in `vim-headless-core` for local behavior and regressions.
2. **Differential oracle tests vs real Neovim** using case files in `rust-core/oracle_cases`.
3. Keep cases deterministic and small; add new cases before/with behavior changes.

### Commands

- Core tests:
  - `cargo test --manifest-path rust-core/crates/vim-headless-core/Cargo.toml`
- Oracle differential suite:
  - `cargo run --manifest-path rust-core/Cargo.toml --features oracle-neovim --bin vim_oracle -- rust-core/oracle_cases`
- Wrapper/FFI tests:
  - `cargo test --manifest-path rust-core/Cargo.toml`

The oracle loop is the main confidence engine. We prefer shipping behavior changes only when oracle parity is preserved (or explicit xfails are documented).

## Porting Philosophy

### Non-negotiable intent

- Keep code as close to Zed as we can.
- Prefer direct copies and shape-preserving adaptations.
- Avoid "creative rewrites" unless required by headless constraints.

### Where deviations are expected

- Any use of Zed-specific runtime types (`DisplaySnapshot`, `Editor`, `Window`, `App`, `Workspace`, `Context`, command palette interceptors).
- Clipboard integration differences (host trait/FFI boundary instead of GPUI clipboard APIs).
- Multi-cursor and UI-driven selection state that depends on Zed internals.

When deviating, keep the algorithm and state machine behavior equivalent whenever possible.

## Key Learnings So Far

1. **Oracle-first development massively reduces risk**.
   - We resolved many subtle Vim edge cases (`cw`, punctuation classes, `e` behavior, newline delete semantics, repeat replay) quickly by testing against Neovim.

2. **Structure first enabled safe extraction**.
   - Moving from monolithic `lib.rs` into Zed-like modules made future line-for-line ports much easier.

3. **Registers are central to correctness**.
   - Many commands look correct superficially but fail in real usage without proper register semantics.

4. **Insert replay is a major complexity hotspot**.
   - `.` after insert-origin commands requires explicit origin tracking, not just "repeat last op".

## Detailed Next Plan

## Phase 1: Tighten Register Parity with Zed

1. Port `write_registers`/`read_register` flow closer to Zed structure.
2. Add oracle cases for:
   - `"_` interactions with delete/change + subsequent paste
   - `"A` append behavior across multiple writes
   - explicit numbered register reads/writes edge cases
3. Add focused unit tests for register transitions.

## Phase 2: Motion/Word Logic Closer to Zed Internals

1. Port boundary-finding logic in a shape closer to Zed motion code.
2. Add oracle cases for newline-heavy and punctuation-heavy motion/operator combos.
3. Keep `CharClassifier` behavior aligned with Zed's classifier model.

## Phase 3: Operator/Action State Machine Alignment

1. Move key-dispatch/operator-pending behavior toward Zed's operator handling patterns.
2. Add cases for ambiguous/pending transitions and count combinations.

## Phase 4: Broader Vim Surface Area

1. Text objects (`iw`, `aw`, pairs) and operator+text-object combinations.
2. Search motions and repeat-find behavior.
3. Macro recording/replay if needed for host requirements.

## Phase 5: Host Adapter Hardening

1. Keep FFI boundary thin and stable.
2. Add smoke/integration tests for Swift bridge call patterns.
3. Define optional host traits for clipboard/search to reduce future deviations.

## Guidance for Future Agent Sessions

1. **Before changing semantics, add or update oracle cases**.
2. **Prefer copying from Zed module-by-module**; preserve naming and flow where practical.
3. **If a direct copy is impossible, document why in commit/notes and keep logic isomorphic.**
4. **Run all 3 loops** (core tests, oracle, wrapper tests) before concluding work.
5. **Avoid broad refactors without parity checks**; do small slices with immediate validation.

## Success Criteria

We are successful when:

- Behavior matches Neovim for targeted command sets.
- Internal organization and algorithms stay close to Zed's implementation.
- Headless abstraction remains usable by non-Zed hosts (Swift app now, others later).
- We can keep iterating quickly with high-confidence oracle feedback.
