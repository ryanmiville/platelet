import Foundation

enum EditOperation {
    case insert(index: Int, text: String)
    case delete(start: Int, end: Int)
    case setCursor(index: Int)
    case setSelection(start: Int, end: Int)
    case setMode(EditorMode)
    case replaceAll(text: String, cursor: Int)
    case noop
}

struct KeyPressEvent {
    let key: String
    let shift: Bool
    let control: Bool
    let option: Bool
    let command: Bool
}

protocol EditorCoreBridge {
    func setBufferText(_ text: String, cursor: Int) -> [EditOperation]
    func handleTextInsert(_ text: String) -> [EditOperation]
    func handleKeyPress(_ event: KeyPressEvent) -> [EditOperation]
}

final class MockEditorCoreBridge: EditorCoreBridge {
    func setBufferText(_ text: String, cursor: Int) -> [EditOperation] {
        [.setCursor(index: min(cursor, text.utf8.count))]
    }

    func handleTextInsert(_ text: String) -> [EditOperation] {
        if text == "\u{1b}" {
            return [.setMode(.normal)]
        }
        return [.noop]
    }

    func handleKeyPress(_ event: KeyPressEvent) -> [EditOperation] {
        if event.key == "escape" {
            return [.setMode(.normal)]
        }
        if event.key == "i" {
            return [.setMode(.insert)]
        }
        return [.noop]
    }
}

final class RustEditorCoreBridge: EditorCoreBridge {
    private struct RustInputEvent: Codable {
        let type: String
        let text: String?
        let cursor: Int?
        let key: String?
        let shift: Bool?
        let control: Bool?
        let option: Bool?
        let command: Bool?
    }

    private struct RustSetMode: Codable {
        let type: String
        let mode: String
    }

    private struct RustInsert: Codable {
        let type: String
        let index: Int
        let text: String
    }

    private struct RustDelete: Codable {
        let type: String
        let start: Int
        let end: Int
    }

    private struct RustSetCursor: Codable {
        let type: String
        let index: Int
    }

    private struct RustSetSelection: Codable {
        let type: String
        let start: Int
        let end: Int
    }

    private struct RustNoop: Codable {
        let type: String
    }

    private struct RustReplaceAll: Codable {
        let type: String
        let text: String
        let cursor: Int
    }

    private enum RustOperation {
        case insert(RustInsert)
        case delete(RustDelete)
        case setCursor(RustSetCursor)
        case setMode(RustSetMode)
        case noop
    }

    private let handle: UnsafeMutableRawPointer

    init?() {
        guard let engineHandle = rymi_engine_new() else {
            return nil
        }
        self.handle = engineHandle
    }

    deinit {
        rymi_engine_free(handle)
    }

    func setBufferText(_ text: String, cursor: Int) -> [EditOperation] {
        apply(
            event: RustInputEvent(
                type: "set_text",
                text: text,
                cursor: cursor,
                key: nil,
                shift: nil,
                control: nil,
                option: nil,
                command: nil
            )
        )
    }

    func handleTextInsert(_ text: String) -> [EditOperation] {
        apply(
            event: RustInputEvent(
                type: "text_insert",
                text: text,
                cursor: nil,
                key: nil,
                shift: nil,
                control: nil,
                option: nil,
                command: nil
            )
        )
    }

    func handleKeyPress(_ event: KeyPressEvent) -> [EditOperation] {
        apply(
            event: RustInputEvent(
                type: "key_press",
                text: nil,
                cursor: nil,
                key: event.key,
                shift: event.shift,
                control: event.control,
                option: event.option,
                command: event.command
            )
        )
    }

    private func apply(event: RustInputEvent) -> [EditOperation] {
        let encoder = JSONEncoder()
        guard let requestData = try? encoder.encode(event) else {
            return [.noop]
        }

        let requestString = String(decoding: requestData, as: UTF8.self)
        guard let requestCString = requestString.cString(using: .utf8) else {
            return [.noop]
        }

        let responsePointer: UnsafeMutablePointer<CChar>? = requestCString.withUnsafeBufferPointer { buffer in
            guard let baseAddress = buffer.baseAddress else {
                return nil
            }
            return rymi_engine_apply_json(handle, baseAddress)
        }

        guard let responsePointer else {
            return [.noop]
        }

        let responseString = String(cString: responsePointer)
        rymi_string_free(responsePointer)

        guard let operations = decodeOperations(from: responseString) else {
            return [.noop]
        }

        return operations
    }

    private func decodeOperations(from json: String) -> [EditOperation]? {
        guard let data = json.data(using: .utf8) else {
            return nil
        }

        guard let rawArray = try? JSONSerialization.jsonObject(with: data) as? [[String: Any]] else {
            return nil
        }

        var decodedOperations: [EditOperation] = []
        let decoder = JSONDecoder()

        for object in rawArray {
            guard let type = object["type"] as? String else {
                continue
            }

            guard let objectData = try? JSONSerialization.data(withJSONObject: object) else {
                continue
            }

            switch type {
            case "insert":
                if let value = try? decoder.decode(RustInsert.self, from: objectData) {
                    decodedOperations.append(.insert(index: value.index, text: value.text))
                }
            case "delete":
                if let value = try? decoder.decode(RustDelete.self, from: objectData) {
                    decodedOperations.append(.delete(start: value.start, end: value.end))
                }
            case "set_cursor":
                if let value = try? decoder.decode(RustSetCursor.self, from: objectData) {
                    decodedOperations.append(.setCursor(index: value.index))
                }
            case "set_selection":
                if let value = try? decoder.decode(RustSetSelection.self, from: objectData) {
                    decodedOperations.append(.setSelection(start: value.start, end: value.end))
                }
            case "set_mode":
                if let value = try? decoder.decode(RustSetMode.self, from: objectData) {
                    decodedOperations.append(.setMode(parseMode(value.mode)))
                }
            case "noop":
                decodedOperations.append(.noop)
            case "replace_all":
                if let value = try? decoder.decode(RustReplaceAll.self, from: objectData) {
                    decodedOperations.append(.replaceAll(text: value.text, cursor: value.cursor))
                }
            default:
                continue
            }
        }

        return decodedOperations
    }

    private func parseMode(_ mode: String) -> EditorMode {
        switch mode {
        case "normal":
            return .normal
        case "visual_char":
            return .visualChar
        case "visual_line":
            return .visualLine
        default:
            return .insert
        }
    }
}

@_silgen_name("rymi_engine_new")
private func rymi_engine_new() -> UnsafeMutableRawPointer?

@_silgen_name("rymi_engine_free")
private func rymi_engine_free(_ handle: UnsafeMutableRawPointer)

@_silgen_name("rymi_engine_apply_json")
private func rymi_engine_apply_json(
    _ handle: UnsafeMutableRawPointer,
    _ eventJSON: UnsafePointer<CChar>
) -> UnsafeMutablePointer<CChar>?

@_silgen_name("rymi_string_free")
private func rymi_string_free(_ value: UnsafeMutablePointer<CChar>)
