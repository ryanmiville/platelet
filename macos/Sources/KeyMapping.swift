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
