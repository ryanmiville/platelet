import Foundation
import SwiftUI

enum EditorMode: String {
    case normal = "NORMAL"
    case insert = "INSERT"
    case visualChar = "VISUAL"
    case visualLine = "VISUAL LINE"
}

struct EditorSelection: Equatable {
    let start: Int
    let end: Int
}

@MainActor
final class AppModel: ObservableObject {
    @Published var text: String
    @Published var mode: EditorMode
    @Published var cursorIndex: Int
    @Published var selection: EditorSelection?

    private let storageURL: URL
    private let persistenceEnabled: Bool
    private let bridge: EditorCoreBridge
    private let traceEnabled: Bool

    init(
        bridge: EditorCoreBridge? = RustEditorCoreBridge(),
        storageURL: URL? = nil,
        persistenceEnabled: Bool = true
    ) {
        self.storageURL = storageURL ?? AppModel.defaultStorageURL()
        self.persistenceEnabled = persistenceEnabled
        self.bridge = bridge ?? MockEditorCoreBridge()
        self.traceEnabled = ProcessInfo.processInfo.environment["RYMI_TRACE_KEYS"] == "1"
        self.text = ""
        self.mode = .insert
        self.cursorIndex = 0
        self.selection = nil
        if persistenceEnabled {
            load()
        }
        apply(self.bridge.setBufferText(text, cursor: cursorIndex))
    }

    func setTextFromUI(_ newText: String, cursor: Int) {
        text = newText
        cursorIndex = cursor
        apply(bridge.setBufferText(newText, cursor: cursor))
        save()
    }

    func setCursorFromUI(_ cursor: Int) {
        if cursorIndex == cursor {
            return
        }
        cursorIndex = cursor
        apply(bridge.setBufferText(text, cursor: cursor))
    }

    func handleKeyPress(_ event: KeyPressEvent) -> Bool {
        let operations = bridge.handleKeyPress(event)
        if traceEnabled {
            let renderedOperations = operations.map(Self.describeOperation).joined(separator: ", ")
            NSLog("key=%@ shift=%d ctrl=%d -> [%@]", event.key, event.shift, event.control, renderedOperations)
        }
        let shouldConsumeEvent = shouldConsume(event: event, operations: operations)
        apply(operations)
        return shouldConsumeEvent
    }

    private func apply(_ operations: [EditOperation]) {
        for operation in operations {
            switch operation {
            case let .insert(index, insertedText):
                applyInsert(index: index, insertedText: insertedText)
            case let .delete(start, end):
                applyDelete(start: start, end: end)
            case let .setCursor(index):
                cursorIndex = index
                if mode != .visualChar && mode != .visualLine {
                    selection = nil
                }
            case let .setSelection(start, end):
                selection = EditorSelection(start: start, end: end)
            case let .setMode(mode):
                self.mode = mode
                if mode != .visualChar && mode != .visualLine {
                    selection = nil
                }
            case let .replaceAll(updatedText, cursor):
                text = updatedText
                cursorIndex = cursor
                selection = nil
            case .noop:
                continue
            }
        }

        save()
    }

    private func shouldConsume(event: KeyPressEvent, operations: [EditOperation]) -> Bool {
        if operations.contains(where: { if case .setMode = $0 { return true } else { return false } }) {
            return true
        }

        if mode == .insert {
            return false
        }

        let ignoredKeys: Set<String> = ["left", "right", "up", "down", "tab"]
        if ignoredKeys.contains(event.key) {
            return false
        }

        if event.control && event.key == "r" {
            return true
        }

        if event.command || event.option || event.control {
            return false
        }

        return true
    }

    private func applyInsert(index: Int, insertedText: String) {
        let safeOffset = max(0, min(index, text.utf8.count))
        let stringIndex = stringIndex(forUTF8Offset: safeOffset, in: text)
        text.insert(contentsOf: insertedText, at: stringIndex)
    }

    private func applyDelete(start: Int, end: Int) {
        let safeStart = max(0, min(start, text.utf8.count))
        let safeEnd = max(safeStart, min(end, text.utf8.count))
        let startIndex = stringIndex(forUTF8Offset: safeStart, in: text)
        let endIndex = stringIndex(forUTF8Offset: safeEnd, in: text)
        text.removeSubrange(startIndex..<endIndex)
    }

    private func stringIndex(forUTF8Offset offset: Int, in content: String) -> String.Index {
        let clamped = max(0, min(offset, content.utf8.count))
        if clamped == 0 {
            return content.startIndex
        }
        if clamped == content.utf8.count {
            return content.endIndex
        }

        let utf8View = content.utf8
        let utf8Index = utf8View.index(utf8View.startIndex, offsetBy: clamped)
        if let stringIndex = String.Index(utf8Index, within: content) {
            return stringIndex
        }

        var fallbackOffset = clamped
        while fallbackOffset > 0 {
            fallbackOffset -= 1
            let fallbackUTF8Index = utf8View.index(utf8View.startIndex, offsetBy: fallbackOffset)
            if let stringIndex = String.Index(fallbackUTF8Index, within: content) {
                return stringIndex
            }
        }

        return content.startIndex
    }

    private func load() {
        guard persistenceEnabled else {
            text = ""
            cursorIndex = 0
            return
        }
        do {
            try FileManager.default.createDirectory(
                at: storageURL.deletingLastPathComponent(),
                withIntermediateDirectories: true
            )
            text = try String(contentsOf: storageURL, encoding: .utf8)
            cursorIndex = text.utf8.count
        } catch {
            text = ""
            cursorIndex = 0
        }
    }

    private func save() {
        guard persistenceEnabled else {
            return
        }
        do {
            try text.write(to: storageURL, atomically: true, encoding: .utf8)
        } catch {
            NSLog("Failed to save note: \(error.localizedDescription)")
        }
    }

    static func defaultStorageURL() -> URL {
        let homeDirectory = FileManager.default.homeDirectoryForCurrentUser
        return homeDirectory
            .appendingPathComponent("Library/Application Support", isDirectory: true)
            .appendingPathComponent("RyMi Notes", isDirectory: true)
            .appendingPathComponent("note.md", isDirectory: false)
    }

    private static func describeOperation(_ operation: EditOperation) -> String {
        switch operation {
        case let .insert(index, text):
            return "insert@\(index):\(text.count)"
        case let .delete(start, end):
            return "delete:\(start)-\(end)"
        case let .setCursor(index):
            return "cursor=\(index)"
        case let .setSelection(start, end):
            return "selection=\(start)-\(end)"
        case let .setMode(mode):
            return "mode=\(mode.rawValue)"
        case let .replaceAll(text, cursor):
            return "replace_all:\(text.count),cursor=\(cursor)"
        case .noop:
            return "noop"
        }
    }
}
