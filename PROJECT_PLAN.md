# RyMi Notes - Foundation Plan

Status: Draft frozen for V1 implementation
Date: 2026-02-24

## V1 Locked Product Contract

- App name: `RyMi Notes` (temporary)
- Global hotkey: `Option+N`
- Window behavior: floating, always-on-top editor
- Default window size: `600x800`
- Persistence model: single note file at `~/Library/Application Support/RyMi Notes/note.md`
- File format: `.md`
- Modes: `Normal`, `Insert`, `Visual Char`, `Visual Line`
- `Esc` in Normal mode does not close window
- Out of scope in V1: markdown rendering, format bar, search, multi-note, custom keymaps, visual block, launch at login

## Goals

- Match Raycast Notes summon/edit feel for a minimal single-note workflow
- Keep UI native and frictionless on macOS
- Keep editor semantics in Rust with deterministic behavior
- Hit low-latency interaction targets from day one

## Architecture

- SwiftUI/AppKit shell handles:
  - global hotkey
  - floating panel/window behavior
  - focus and activation
  - rendering and animation
- Rust core handles:
  - buffer model
  - cursor and selections
  - Vim state machine and commands
  - undo/redo
- FFI boundary (`uniffi`, in-process):
  - input events in (`KeyEvent`, text input, commands)
  - delta edit operations out (`EditOps[]`)
  - avoid full document copies on each keypress

## Performance SLOs

- Hotkey -> visible window: p95 < 120ms
- Keydown -> painted result: p95 < 12ms
- First key after summon dropped: 0

## Phases

### Phase 0 - Contracts and Measurement (1 day)

- Freeze interaction contract and mode behavior
- Finalize Swift <-> Rust API types
- Add instrumentation plan and acceptance gates

Exit criteria:
- No behavior ambiguity remains
- Interface schema documented

### Phase 1 - macOS Shell and Summon UX (3-5 days)

- Implement global hotkey toggle (`Option+N`)
- Implement floating always-on-top window
- Apply fast but subtle open/close animation
- Guarantee editor focus on summon

Exit criteria:
- 100 toggle cycles with no focus miss
- First key never dropped

### Phase 2 - Rust Text Engine (4-6 days)

- Implement buffer, cursor/selection, edit transactions
- Implement undo/redo
- Add strict invariants and panic-safe behavior

Exit criteria:
- Unit tests pass for insert/delete/newline/paste/undo/redo

### Phase 3 - Bridge Integration (2-3 days)

- Wire Swift input pipeline to Rust engine
- Apply batched delta edit operations
- Add latency metrics for summon and typing paths

Exit criteria:
- Typing/paste stress passes
- Latency metrics available in dev runs

### Phase 4 - Vim V1 (6-10 days)

- Modes: Normal/Insert/Visual Char/Visual Line
- Commands:
  - motions: `h j k l w b e 0 $ gg G`
  - edits/actions: `x dd yy p P i a o O v V Esc u Ctrl-r`
  - counts: `3w`, `2dd`, `5x` and similar
- Add minimal mode indicator

Exit criteria:
- Command-sequence tests pass
- Visual Line semantics verified

### Phase 5 - Persistence and Recovery (2-4 days)

- Autosave with debounce
- Flush on hide/terminate
- Atomic file writes
- Restore text/cursor/mode on reopen

Exit criteria:
- Forced-kill/relaunch tests show no meaningful data loss

### Phase 6 - Feel Polish (3-5 days)

- Tune typography, spacing, caret, scrolling, panel look
- Remove p95/p99 latency spikes

Exit criteria:
- Interaction feels instant in daily use
- SLOs met

### Phase 7 - Hardening and Future Seams (2-4 days)

- Validate multi-monitor, Spaces, fullscreen, IME/dead-key behavior
- Add scaffolding for future config, autosize, multi-note, markdown/search features

Exit criteria:
- Stable V1 baseline for future expansion

## V1 Test Matrix

- Mode transitions: Insert/Normal/Visual Char/Visual Line
- Motions and boundaries: line and file edges
- Counts with motions and operators
- Linewise behavior for `dd`, `yy`, `p/P`
- Undo/redo integrity across mixed command sequences
- Edge files: empty, single-line, large paste, trailing newline variants

## Risks and Mitigations

- UTF-16 (Swift) vs Rust indexing mismatch
  - Mitigate with explicit offset conversion layer and tests
- FFI chattiness causing latency
  - Mitigate with batched ops and no full-text roundtrips
- Focus race on summon
  - Mitigate with activation/focus handshake before key dispatch
- Vim scope creep
  - Mitigate by freezing V1 command set

## Post-V1 Backlog

- Config system (including optional close on `Esc` in Normal)
- Autosize-to-content
- Multi-note model and navigation
- Markdown rendering/format/search
- Launch at login
