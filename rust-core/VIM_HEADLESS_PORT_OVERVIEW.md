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

- Oracle cases: **138/138 passing**
- Core unit tests: **39/39 passing**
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
6. Expanded oracle suite from early baseline to **138** passing cases.
7. Completed Phase A hardening slice for object/repeat edge cases:
   - added escaped-quote, counted-object, mixed-nested-delimiter, and dot-repeat object parity cases
   - fixed count-aware delimiter object targeting (`d2i(`, `c2a{` class)
   - fixed dot-repeat parity for quote around-change and whitespace behavior
8. Landed major Phase B Zed-lift structure pass:
   - replaced ad-hoc pending operator state with typed Zed-shaped operator stack (`Delete/Yank/Change/Object`)
   - moved object/non-object operator execution into `normal_ops` with `normal_object` / `normal_operator` routing
   - reduced `key_dispatch` to mostly key parsing + state transitions
9. Lifted text-object internals closer to Zed helper flow:
   - added unified `surrounding_markers_*` path for delimiter/quote object targeting and whitespace policy
   - reworked paragraph selection to run-based model closer to Zed `paragraph` behavior
   - improved sentence boundary detection (fillers + double-newline boundary) and around-word whitespace-between-words behavior
10. Added and fixed regressions via oracle-first edge packs:
   - sentence fillers/count/insert-repeat cases
    - `aw` whitespace + first-word-indent edge cases
    - multiline inner-delimiter trim + dot-repeat parity cases
11. Landed Phase C find-motion seed with Zed-shaped state:
    - normal-mode `f/F/t/T` + `;`/`,` repeat
    - operator-pending find motions (`d/c/y` + `f/F/t/T`)
    - repeat support for operator-find edits (`.` parity via typed replay intents)
12. Hardened find-motion edge behavior under oracle:
    - not-found no-op behavior
    - line-boundary stop behavior
    - count overshoot no-op behavior
    - reverse/forward repeat interplay after `t/T` + `;`/`,`
13. Added deep hardening pack for find/operator/register interactions:
    - multibyte find + operator + dot-repeat cases
    - reverse operator-find (`dF`/`dT`/`cT`/`yF`) count/repeat/register coverage
    - black-hole + named register behavior under find-operator flows
14. Added fast Swift bridge feedback loop (no app launch required):
    - Swift FFI scenario test harness driving real `RustEditorCoreBridge`
    - fixture-driven bridge scenarios under `macos/Tests/Fixtures`
    - one-command loop script `scripts/test-bridge-fast` running Swift tests + bridge-sensitive Rust oracle subset
15. Added bridge key-mapping extraction and unit coverage:
    - extracted key normalization into `macos/Sources/KeyMapping.swift`
    - added table-driven key-mapping tests (`KeyMappingTests`) for special keys and default character passthrough
    - upgraded bridge scenario test diagnostics with per-step state traces for faster triage
16. Expanded Swift bridge scenario coverage from baseline set to 40 fixtures:
    - added shifted operator-find, count+find, register-prefix, quote-object, mode-transition, and boundary/not-found chains
    - validated expanded suite under `swift test --package-path macos` and `scripts/test-bridge-fast`
17. Added AppModel adapter state-sync tests:
    - `AppModelStateSyncTests` now covers visual-selection/visual-line clear on escape, visual-line delete/change transitions, selection clear on non-visual cursor updates, and register-prefixed find chain flow through `AppModel`
    - added test-friendly AppModel init options (`storageURL`, `persistenceEnabled`) to avoid filesystem coupling in tests
18. Added explicit event-path key translation coverage:
    - extracted `KeyEventTranslator` to translate keycode/modifiers into `KeyPressEvent`
    - added `KeyEventTranslatorTests` for shifted punctuation and special-key modifier propagation
19. Stabilized bridge scenario runner isolation:
    - fresh `RustEditorCoreBridge` per scenario in `BridgeScenarioTests`
    - normal-mode scenario bootstrap now restores requested cursor after initial escape setup

## Phase A Status: Completed

- Added oracle coverage for escaped quotes, count-heavy objects, mixed nested delimiters, and missing object dot-repeat flows.
- Closed parity gaps discovered by new cases (counted delimiter object depth + quote around-change repeat semantics).
- Current full loop status: oracle **138/138**, core **39/39**, wrapper **2/2**.

## Next Phase B: Zed-Lift Pass (Now Feasible)

1. Continue line-shape alignment with Zed:
   - `text_objects.rs` helper ordering/naming polish for easier side-by-side with `zed/crates/vim/src/object.rs`
   - `normal_ops.rs` routing flow polish for easier side-by-side with `zed/crates/vim/src/normal.rs`
2. Keep host adapters only at unavoidable boundaries (no Zed runtime types in core).
3. Preserve oracle green after each slice; add edge cases first for any semantic changes.

## Next Phase C: Find Surface Hardening

1. Harden find/search edges (`f/F/t/T`, `;`, `,`) with not-found, boundary, and reverse-repeat coverage.
2. Continue operator-find hardening (`d/c/y` + `f/F/t/T`) with multibyte/count/repeat/register edge packs.
3. Defer `/`/`?` and macros unless host workflows require them.

## Next Phase D: Host Adapter Hardening

1. Add pure event-path tests around `EditorTextView` key event translation (NSEvent modifiers -> `KeyPressEvent`) for high-risk shifted and punctuation keys.
2. Keep bridge scenario expansion bug-driven (promote real app issues to fixture cases).
3. Keep FFI boundary stable and minimal.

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
