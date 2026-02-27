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
- Repeat: `.` for delete/paste and insert-origin changes (`i/a/A/o/O/cw/cc/C` + object-driven change origins)
- Registers:
  - unnamed (`"`)
  - yank register (`0`)
  - numbered delete registers (`1..9`)
  - small-delete register (`-`)
  - named registers (`a-z`) + append (`A-Z`)
  - black-hole (`_`) for writes
  - explicit register prefix handling (`"{reg}`) for ops and paste
- Text objects (operator + visual object flows):
  - words: `iw`, `aw`
  - delimiters: `i(`/`a(`, `i)`/`a)`, `ib`/`ab`, `i[`/`a[`, `i]`/`a]`, `i{`/`a{`, `i}`/`a}`, `iB`/`aB`, `i<`/`a<`, `i>`/`a>`
  - quotes: `i"`/`a"`, `i'`/`a'`, ``i` ``/``a` ``
  - prose: `ip`/`ap`, `is`/`as`
- Visual object selection commands now supported for same object families (`vi...`, `va...`) with downstream `d/c/y` actions.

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

### Current parity snapshot

- Oracle cases: **94/94 passing**
- Core unit tests: **37/37 passing**
- FFI wrapper tests: **2/2 passing**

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

5. **Object ops must be replayed by semantic identity, not char count**.
   - Repeating `di[`/`da{` as "delete N chars" breaks quickly. Stable parity came from storing object intent (`DeleteDelimitedObject`, object change origins) and replaying that intent.

6. **Key normalization and register capture ordering matter**.
   - Uppercase normalization (`A`/`I`) fixed app behavior, but initially broke register append (`"A`) until register-prefix capture was handled before key normalization.

7. **Visual object + register prefix interaction is subtle**.
   - `"` must not steal quote-object keys when object parsing is pending (`vi"`, `di"`). Guarding this in dispatch avoided hard-to-debug modal leaks.

8. **Around/inside delimiter whitespace policy differs by object family**.
   - Quote around objects needed Vim-like surrounding-space behavior; delimiter around objects needed cleaner include-delimiters behavior. Reusing one policy for all caused oracle failures.

## Detailed Next Plan

## Completed Since Last Version

1. Implemented and validated explicit register semantics and lifecycle improvements:
   - register prefix parsing and consumption (`"{reg}`)
   - append behavior (`"A`), black-hole (`"_`), numbered reads/writes, small delete storage
2. Ported motion boundaries closer to Zed-style helper shape (`next/previous/end` targets with classifier-driven boundaries).
3. Implemented text objects broadly across operator-pending and visual object flows:
   - words, delimiters, quotes, paragraphs, sentences
4. Added repeat support for object-driven changes/deletes where needed.
5. Fixed bridge-facing key behavior issue (`A`/`I` in app) via uppercase normalization + correct register capture order.
6. Expanded oracle suite from early baseline to **94** passing cases.
7. Completed Phase A hardening slice for object/repeat edge cases:
   - added escaped-quote, counted-object, mixed-nested-delimiter, and dot-repeat object parity cases
   - fixed count-aware delimiter object targeting (`d2i(`, `c2a{` class)
   - fixed dot-repeat parity for quote around-change and whitespace behavior

## Phase A Status: Completed

- Added oracle coverage for escaped quotes, count-heavy objects, mixed nested delimiters, and missing object dot-repeat flows.
- Closed parity gaps discovered by new cases (counted delimiter object depth + quote around-change repeat semantics).
- Current full loop status: oracle **94/94**, core **37/37**, wrapper **2/2**.

## Next Phase B: Zed-Lift Pass (Now Feasible)

1. Identify hot modules with largest custom logic vs Zed:
   - `text_objects.rs`
   - object dispatch branches in `key_dispatch.rs`
2. Replace custom helpers with Zed-shaped helper flow where possible, preserving behavior under oracle.
3. Keep host adapters only at unavoidable boundaries (no Zed runtime types in core).

## Next Phase C: Search/Find and Macro Surface

1. Add incremental search/find behavior (`f/F/t/T`, `;`, `,`) with oracle-first cases.
2. Add macro recording/replay if required by host workflows.

## Next Phase D: Host Adapter Hardening

1. Add focused integration tests around Swift bridge key translation and mode transitions.
2. Keep FFI boundary stable and minimal.

## Guidance for Future Agent Sessions

1. **Before changing semantics, add or update oracle cases**.
2. **Prefer copying from Zed module-by-module**; preserve naming and flow where practical.
3. **If a direct copy is impossible, document why in commit/notes and keep logic isomorphic.**
4. **Run all 3 loops** (core tests, oracle, wrapper tests) before concluding work.
5. **Avoid broad refactors without parity checks**; do small slices with immediate validation.
6. **When fixing app-only bugs (Swift bridge), add a core/oracle case if semantics changed** so regressions stay caught in Rust CI loops.

## Success Criteria

We are successful when:

- Behavior matches Neovim for targeted command sets.
- Internal organization and algorithms stay close to Zed's implementation.
- Headless abstraction remains usable by non-Zed hosts (Swift app now, others later).
- We can keep iterating quickly with high-confidence oracle feedback.
