import XCTest
@testable import RyMiNotesApp

@MainActor
final class AppModelStateSyncTests: XCTestCase {
    func testVisualLineSelectionClearsOnEscape() {
        guard let bridge = RustEditorCoreBridge() else {
            XCTFail("failed to init RustEditorCoreBridge")
            return
        }
        let model = AppModel(
            bridge: bridge,
            storageURL: temporaryStorageURL(),
            persistenceEnabled: false
        )

        model.setTextFromUI("a\nb\nc\n", cursor: 2)
        _ = model.handleKeyPress(key("escape"))
        _ = model.handleKeyPress(key("v", shift: true))

        XCTAssertEqual(model.mode, .visualLine)
        XCTAssertNotNil(model.selection)

        _ = model.handleKeyPress(key("escape"))
        XCTAssertEqual(model.mode, .normal)
        XCTAssertNil(model.selection)
    }

    func testVisualLineDeleteClearsSelectionAndReturnsNormal() {
        guard let bridge = RustEditorCoreBridge() else {
            XCTFail("failed to init RustEditorCoreBridge")
            return
        }
        let model = AppModel(
            bridge: bridge,
            storageURL: temporaryStorageURL(),
            persistenceEnabled: false
        )

        model.setTextFromUI("a\nb\nc\n", cursor: 2)
        _ = model.handleKeyPress(key("escape"))
        _ = model.handleKeyPress(key("v", shift: true))
        _ = model.handleKeyPress(key("d"))

        XCTAssertEqual(model.text, "b\nc\n")
        XCTAssertEqual(model.mode, .normal)
        XCTAssertNil(model.selection)
    }

    func testVisualLineChangeEntersInsertAndClearsSelection() {
        guard let bridge = RustEditorCoreBridge() else {
            XCTFail("failed to init RustEditorCoreBridge")
            return
        }
        let model = AppModel(
            bridge: bridge,
            storageURL: temporaryStorageURL(),
            persistenceEnabled: false
        )

        model.setTextFromUI("a\nb\nc\n", cursor: 2)
        _ = model.handleKeyPress(key("escape"))
        _ = model.handleKeyPress(key("v", shift: true))
        _ = model.handleKeyPress(key("c"))

        XCTAssertEqual(model.text, "b\nc\n")
        XCTAssertEqual(model.mode, .insert)
        XCTAssertNil(model.selection)
    }

    func testVisualSelectionClearsOnEscape() {
        guard let bridge = RustEditorCoreBridge() else {
            XCTFail("failed to init RustEditorCoreBridge")
            return
        }
        let model = AppModel(
            bridge: bridge,
            storageURL: temporaryStorageURL(),
            persistenceEnabled: false
        )

        model.setTextFromUI("abcdef", cursor: 1)
        _ = model.handleKeyPress(key("escape"))
        _ = model.handleKeyPress(key("v"))
        _ = model.handleKeyPress(key("l"))

        XCTAssertEqual(model.mode, .visualChar)
        XCTAssertNotNil(model.selection)

        _ = model.handleKeyPress(key("escape"))
        XCTAssertEqual(model.mode, .normal)
        XCTAssertNil(model.selection)
    }

    func testCursorUpdateFromCoreClearsSelectionOutsideVisualModes() {
        guard let bridge = RustEditorCoreBridge() else {
            XCTFail("failed to init RustEditorCoreBridge")
            return
        }
        let model = AppModel(
            bridge: bridge,
            storageURL: temporaryStorageURL(),
            persistenceEnabled: false
        )

        model.setTextFromUI("abcdef", cursor: 1)
        _ = model.handleKeyPress(key("escape"))
        _ = model.handleKeyPress(key("v"))
        _ = model.handleKeyPress(key("l"))
        XCTAssertNotNil(model.selection)

        _ = model.handleKeyPress(key("d"))
        XCTAssertEqual(model.mode, .normal)
        XCTAssertNil(model.selection)
    }

    func testRegisterPrefixedFindChainAppliesThroughAppModel() {
        guard let bridge = RustEditorCoreBridge() else {
            XCTFail("failed to init RustEditorCoreBridge")
            return
        }
        let model = AppModel(
            bridge: bridge,
            storageURL: temporaryStorageURL(),
            persistenceEnabled: false
        )

        model.setTextFromUI("abcde", cursor: 1)
        _ = model.handleKeyPress(key("escape"))
        model.setCursorFromUI(1)

        _ = model.handleKeyPress(key("\""))
        _ = model.handleKeyPress(key("a"))
        _ = model.handleKeyPress(key("d"))
        _ = model.handleKeyPress(key("f"))
        _ = model.handleKeyPress(key("d"))
        _ = model.handleKeyPress(key("\""))
        _ = model.handleKeyPress(key("a"))
        _ = model.handleKeyPress(key("p"))

        XCTAssertEqual(model.text, "aebcd")
        XCTAssertEqual(model.cursorIndex, 4)
        XCTAssertEqual(model.mode, .normal)
    }

    func testRegisterPrefixDoesNotLeakAcrossVisualEscape() {
        guard let bridge = RustEditorCoreBridge() else {
            XCTFail("failed to init RustEditorCoreBridge")
            return
        }
        let model = AppModel(
            bridge: bridge,
            storageURL: temporaryStorageURL(),
            persistenceEnabled: false
        )

        model.setTextFromUI("one two", cursor: 0)
        _ = model.handleKeyPress(key("escape"))

        _ = model.handleKeyPress(key("\""))
        _ = model.handleKeyPress(key("a"))
        _ = model.handleKeyPress(key("v"))
        _ = model.handleKeyPress(key("escape"))

        _ = model.handleKeyPress(key("y"))
        _ = model.handleKeyPress(key("w"))
        _ = model.handleKeyPress(key("\""))
        _ = model.handleKeyPress(key("a"))
        _ = model.handleKeyPress(key("p"))

        XCTAssertEqual(model.text, "one two")
        XCTAssertEqual(model.cursorIndex, 0)
        XCTAssertEqual(model.mode, .normal)
    }

    func testInvalidVisualObjectKeyThenEscapeResetsCleanly() {
        guard let bridge = RustEditorCoreBridge() else {
            XCTFail("failed to init RustEditorCoreBridge")
            return
        }
        let model = AppModel(
            bridge: bridge,
            storageURL: temporaryStorageURL(),
            persistenceEnabled: false
        )

        model.setTextFromUI("\"abc\" x", cursor: 1)
        _ = model.handleKeyPress(key("escape"))

        _ = model.handleKeyPress(key("v"))
        _ = model.handleKeyPress(key("i"))
        _ = model.handleKeyPress(key("z"))
        _ = model.handleKeyPress(key("escape"))

        XCTAssertEqual(model.text, "\"abc\" x")
        XCTAssertEqual(model.mode, .normal)
        XCTAssertNil(model.selection)
    }

    private func key(_ key: String, shift: Bool = false, control: Bool = false) -> KeyPressEvent {
        KeyPressEvent(key: key, shift: shift, control: control, option: false, command: false)
    }

    private func temporaryStorageURL() -> URL {
        FileManager.default.temporaryDirectory
            .appendingPathComponent("rymi-notes-tests")
            .appendingPathComponent(UUID().uuidString)
            .appendingPathExtension("md")
    }
}
