import AppKit
import XCTest
@testable import RyMiNotesApp

final class KeyEventTranslatorTests: XCTestCase {
    func testSpecialKeyTranslationPreservesModifiers() {
        let event = KeyEventTranslator.keyPressEvent(
            keyCode: 53,
            charactersIgnoringModifiers: nil,
            modifierFlags: [.shift, .control]
        )

        XCTAssertEqual(event.key, "escape")
        XCTAssertTrue(event.shift)
        XCTAssertTrue(event.control)
        XCTAssertFalse(event.option)
        XCTAssertFalse(event.command)
    }

    func testPunctuationShiftTranslationUsesCharactersIgnoringModifiers() {
        let event = KeyEventTranslator.keyPressEvent(
            keyCode: 41,
            charactersIgnoringModifiers: ";",
            modifierFlags: [.shift]
        )

        XCTAssertEqual(event.key, ";")
        XCTAssertTrue(event.shift)
    }

    func testQuoteKeyTranslation() {
        let event = KeyEventTranslator.keyPressEvent(
            keyCode: 39,
            charactersIgnoringModifiers: "\"",
            modifierFlags: []
        )

        XCTAssertEqual(event.key, "\"")
        XCTAssertFalse(event.shift)
        XCTAssertFalse(event.control)
        XCTAssertFalse(event.option)
        XCTAssertFalse(event.command)
    }
}
