# Core Editor Next Steps

Date: 2026-02-25
Status: Proposed priority order

## 1) Vim Correctness Pass (Highest Impact)

Tighten parity for commands already implemented before adding lots of new surface area.

Focus areas:
- `cw` behavior around whitespace and punctuation
- `p/P` cursor placement and edge cases
- word-boundary handling for `w/b/e`
- EOF and trailing-newline behavior
- visual selection inclusivity/exclusivity details

Action:
- Add golden sequence tests based on realistic note-edit workflows.

## 2) Dot Repeat + Undo Granularity

Add `.` to repeat last change command and ensure undo grouping feels Vim-like.

Focus areas:
- Insert bursts grouped as one undo step
- Operator actions grouped as one undo step
- Dot-repeat of common edits (`x`, `dw`, `cw`, `p`)

## 3) System Clipboard Integration

Bridge unnamed register behavior with macOS clipboard for real-world note editing.

Decision to make:
- Default policy for yank/delete -> system clipboard (always on in V1, or staged)

## 4) Search Fundamentals

Implement minimal search core:
- `/` forward search
- `n` / `N` navigation

Keep first pass simple and reliable.

## 5) Motion/Operator Composition Completeness

Add high-value missing pieces after correctness pass:
- `f/F/t/T`, `;`, `,`
- `J`
- starter text objects like `ciw`, `diw`

## 6) Feel + Latency Polish Loop

Continuously tighten perceived responsiveness and interaction quality:
- keydown -> op -> render latency p95/p99 checks
- scroll/focus/cursor behavior under rapid command sequences
- remove any dropped-keystroke/focus race regressions

## Recommended Immediate Next Work Item

Start with a tests-first Vim correctness pass (#1):
1. Build a short parity bug list from current behavior.
2. Add failing golden tests for each bug.
3. Fix one by one until suite is green.
