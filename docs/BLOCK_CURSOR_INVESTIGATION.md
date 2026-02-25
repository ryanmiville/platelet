# Block Cursor Investigation Notes

Date: 2026-02-25
Status: Paused (feature reverted)

## Goal

Show a Vim-style block cursor in `NORMAL` mode (and later style variants in visual modes).

## What Was Tried

1. Added mode-aware cursor styling in `KeyHandlingTextView`:
   - Insert -> bar cursor
   - Normal -> block cursor
   - Visual -> tinted block cursor

2. Implemented custom cursor drawing by overriding:
   - `drawInsertionPoint(in:color:turnedOn:)`
   - computed glyph-based block rect from `layoutManager` and `textContainer`

3. Added a fallback overlay draw path using `draw(_:)` to force block rendering when insertion-point draw did not appear.

4. Added invalidation tracking (`lastBlockCursorRect`) to clear stale block rectangles when selection/cursor moved.

5. Tried insertion-point color changes:
   - `.clear` in normal/visual to hide bar cursor
   - `.labelColor` to restore visibility when cursor disappeared

## Observed Failures

- Ghost block artifact: stale block remained at an old location while cursor moved.
- Invisible cursor: in some states block rendering did not appear.
- Bar fallback: after further fixes, normal mode showed only standard blinking bar, not block.
- Behavior varied with repaint timing and insertion-point blink callbacks.

## Key Learnings

1. `NSTextView` insertion-point rendering is timing-sensitive; mixing custom insertion drawing with overlay drawing caused inconsistent results.
2. Maintaining a separate “last drawn cursor rect” is necessary if painting custom cursor directly into text view, but still fragile.
3. Using insertion-point color toggles alone is insufficient for reliable mode cursor switching.
4. A dedicated cursor overlay layer/view synced to current glyph rect is likely the most robust approach.

## Recommended Next Approach (when resumed)

1. Keep native insertion point enabled for Insert mode.
2. Add an explicit overlay cursor view for Normal/Visual modes:
   - absolute rect from current glyph at caret
   - updated on selection/cursor/mode/layout/scroll changes
3. Do not draw cursor in `draw(_:)` or `drawInsertionPoint(...)` for block mode.
4. Hide native insertion point only while overlay cursor is active.
5. Add a small manual test checklist:
   - mode switch at EOF and middle of file
   - cursor movement across lines and wrapped lines
   - scroll while in normal mode
   - visual mode selection + cursor updates
