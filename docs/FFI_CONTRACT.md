# FFI Contract Draft

## Input

- `SetText { text, cursor }`
- `TextInsert { text }`
- `KeyPress { key, shift, control, option, command }`

## Output

- `Insert { index, text }`
- `Delete { start, end }`
- `SetCursor { index }`
- `SetMode { mode }`
- `Noop`

## Constraints

- Rust owns semantic editor state
- Swift applies returned operations to UI state
- Boundary should avoid full buffer copies per keystroke
