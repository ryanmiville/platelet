import XCTest
@testable import RyMiNotesApp

final class KeyMappingTests: XCTestCase {
    func testSpecialKeyCodesMapToNamedKeys() {
        XCTAssertEqual(KeyMapping.keyName(keyCode: 53, charactersIgnoringModifiers: nil), "escape")
        XCTAssertEqual(KeyMapping.keyName(keyCode: 123, charactersIgnoringModifiers: nil), "left")
        XCTAssertEqual(KeyMapping.keyName(keyCode: 124, charactersIgnoringModifiers: nil), "right")
        XCTAssertEqual(KeyMapping.keyName(keyCode: 125, charactersIgnoringModifiers: nil), "down")
        XCTAssertEqual(KeyMapping.keyName(keyCode: 126, charactersIgnoringModifiers: nil), "up")
    }

    func testDefaultKeyMappingUsesCharactersIgnoringModifiers() {
        XCTAssertEqual(KeyMapping.keyName(keyCode: 0, charactersIgnoringModifiers: "f"), "f")
        XCTAssertEqual(KeyMapping.keyName(keyCode: 0, charactersIgnoringModifiers: ";"), ";")
        XCTAssertEqual(KeyMapping.keyName(keyCode: 0, charactersIgnoringModifiers: ","), ",")
        XCTAssertEqual(KeyMapping.keyName(keyCode: 0, charactersIgnoringModifiers: "\""), "\"")
    }

    func testDefaultKeyMappingFallsBackToEmptyString() {
        XCTAssertEqual(KeyMapping.keyName(keyCode: 0, charactersIgnoringModifiers: nil), "")
    }
}
