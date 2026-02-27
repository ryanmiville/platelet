import AppKit

enum KeyMapping {
    static func keyName(keyCode: UInt16, charactersIgnoringModifiers: String?) -> String {
        switch keyCode {
        case 53:
            return "escape"
        case 123:
            return "left"
        case 124:
            return "right"
        case 125:
            return "down"
        case 126:
            return "up"
        default:
            return charactersIgnoringModifiers ?? ""
        }
    }

    static func keyName(for event: NSEvent) -> String {
        keyName(keyCode: event.keyCode, charactersIgnoringModifiers: event.charactersIgnoringModifiers)
    }
}

enum KeyEventTranslator {
    static func keyPressEvent(
        keyCode: UInt16,
        charactersIgnoringModifiers: String?,
        modifierFlags: NSEvent.ModifierFlags
    ) -> KeyPressEvent {
        KeyPressEvent(
            key: KeyMapping.keyName(keyCode: keyCode, charactersIgnoringModifiers: charactersIgnoringModifiers),
            shift: modifierFlags.contains(.shift),
            control: modifierFlags.contains(.control),
            option: modifierFlags.contains(.option),
            command: modifierFlags.contains(.command)
        )
    }

    static func keyPressEvent(for event: NSEvent) -> KeyPressEvent {
        keyPressEvent(
            keyCode: event.keyCode,
            charactersIgnoringModifiers: event.charactersIgnoringModifiers,
            modifierFlags: event.modifierFlags
        )
    }
}
