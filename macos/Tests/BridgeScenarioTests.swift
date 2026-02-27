import Foundation
import XCTest
@testable import RyMiNotesApp

private struct BridgeScenario: Decodable {
    struct Step: Decodable {
        let type: String
        let key: String?
        let text: String?
        let shift: Bool?
        let control: Bool?
        let option: Bool?
        let command: Bool?
    }

    let name: String
    let initialText: String
    let initialCursor: Int
    let initialMode: String
    let steps: [Step]
    let expectedText: String
    let expectedCursor: Int
    let expectedMode: String

    enum CodingKeys: String, CodingKey {
        case name
        case initialText = "initial_text"
        case initialCursor = "initial_cursor"
        case initialMode = "initial_mode"
        case steps
        case expectedText = "expected_text"
        case expectedCursor = "expected_cursor"
        case expectedMode = "expected_mode"
    }
}

private final class BridgeHarness {
    private let bridge: EditorCoreBridge
    private(set) var text: String
    private(set) var cursor: Int
    private(set) var mode: EditorMode
    private(set) var selection: EditorSelection?

    init(bridge: EditorCoreBridge, text: String, cursor: Int, mode: EditorMode) {
        self.bridge = bridge
        self.text = text
        self.cursor = cursor
        self.mode = mode
        self.selection = nil

        apply(bridge.setBufferText(text, cursor: cursor))
        if mode == .normal {
            apply(bridge.handleKeyPress(KeyPressEvent(
                key: "escape",
                shift: false,
                control: false,
                option: false,
                command: false
            )))
            apply(bridge.setBufferText(text, cursor: cursor))
        }
    }

    func run(step: BridgeScenario.Step) {
        switch step.type {
        case "key":
            guard let key = step.key else { return }
            apply(bridge.handleKeyPress(KeyPressEvent(
                key: key,
                shift: step.shift ?? false,
                control: step.control ?? false,
                option: step.option ?? false,
                command: step.command ?? false
            )))
        case "text":
            guard let text = step.text else { return }
            apply(bridge.handleTextInsert(text))
        default:
            return
        }
    }

    var snapshotDescription: String {
        "text=\(text.debugDescription), cursor=\(cursor), mode=\(mode.rawValue)"
    }

    private func apply(_ operations: [EditOperation]) {
        for operation in operations {
            switch operation {
            case let .insert(index, insertedText):
                let safeOffset = max(0, min(index, text.utf8.count))
                let stringIndex = stringIndex(forUTF8Offset: safeOffset)
                text.insert(contentsOf: insertedText, at: stringIndex)
            case let .delete(start, end):
                let safeStart = max(0, min(start, text.utf8.count))
                let safeEnd = max(safeStart, min(end, text.utf8.count))
                let startIndex = stringIndex(forUTF8Offset: safeStart)
                let endIndex = stringIndex(forUTF8Offset: safeEnd)
                text.removeSubrange(startIndex..<endIndex)
            case let .setCursor(index):
                cursor = index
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
                self.cursor = cursor
                selection = nil
            case .noop:
                continue
            }
        }
    }

    private func stringIndex(forUTF8Offset offset: Int) -> String.Index {
        let clamped = max(0, min(offset, text.utf8.count))
        if clamped == 0 {
            return text.startIndex
        }
        if clamped == text.utf8.count {
            return text.endIndex
        }

        let utf8View = text.utf8
        let utf8Index = utf8View.index(utf8View.startIndex, offsetBy: clamped)
        if let stringIndex = String.Index(utf8Index, within: text) {
            return stringIndex
        }

        var fallbackOffset = clamped
        while fallbackOffset > 0 {
            fallbackOffset -= 1
            let fallbackUTF8Index = utf8View.index(utf8View.startIndex, offsetBy: fallbackOffset)
            if let stringIndex = String.Index(fallbackUTF8Index, within: text) {
                return stringIndex
            }
        }

        return text.startIndex
    }
}

final class BridgeScenarioTests: XCTestCase {
    func testBridgeScenarios() throws {
        for scenario in try loadScenarios() {
            guard let bridge = RustEditorCoreBridge() else {
                XCTFail("failed to init RustEditorCoreBridge: \(scenario.name)")
                return
            }
            let initialMode: EditorMode = scenario.initialMode == "normal" ? .normal : .insert
            let harness = BridgeHarness(
                bridge: bridge,
                text: scenario.initialText,
                cursor: scenario.initialCursor,
                mode: initialMode
            )

            var trace: [String] = ["start -> \(harness.snapshotDescription)"]

            for (index, step) in scenario.steps.enumerated() {
                harness.run(step: step)
                trace.append("step \(index) \(renderStep(step)) -> \(harness.snapshotDescription)")
            }

            let expectedMode: EditorMode = scenario.expectedMode == "normal" ? .normal : .insert
            let diagnostics = "scenario=\(scenario.name)\n\(trace.joined(separator: "\n"))"

            XCTAssertEqual(harness.text, scenario.expectedText, "text mismatch\n\(diagnostics)")
            XCTAssertEqual(harness.cursor, scenario.expectedCursor, "cursor mismatch\n\(diagnostics)")
            XCTAssertEqual(harness.mode, expectedMode, "mode mismatch\n\(diagnostics)")
        }
    }

    private func renderStep(_ step: BridgeScenario.Step) -> String {
        if step.type == "key" {
            return "key(\(step.key ?? ""), shift=\(step.shift ?? false), ctrl=\(step.control ?? false), opt=\(step.option ?? false), cmd=\(step.command ?? false))"
        }
        if step.type == "text" {
            return "text(\((step.text ?? "").debugDescription))"
        }
        return step.type
    }

    private func loadScenarios() throws -> [BridgeScenario] {
        guard let fileURLs = Bundle.module.urls(forResourcesWithExtension: "json", subdirectory: nil) else {
            throw NSError(domain: "BridgeScenarioTests", code: 1)
        }
        let sortedURLs = fileURLs.sorted { $0.lastPathComponent < $1.lastPathComponent }

        let decoder = JSONDecoder()
        return try sortedURLs.map { url in
            let data = try Data(contentsOf: url)
            return try decoder.decode(BridgeScenario.self, from: data)
        }
    }
}
