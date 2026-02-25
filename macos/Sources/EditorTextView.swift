import AppKit
import SwiftUI

struct EditorTextView: NSViewRepresentable {
    @Binding var text: String
    @Binding var cursorIndex: Int
    @Binding var selection: EditorSelection?
    var onTextChange: (String, Int) -> Void
    var onCursorChange: (Int) -> Void
    var onKeyPress: (KeyPressEvent) -> Bool

    func makeNSView(context: Context) -> NSScrollView {
        let scrollView = NSScrollView()
        scrollView.drawsBackground = false
        scrollView.hasVerticalScroller = true
        scrollView.hasHorizontalScroller = false
        scrollView.autohidesScrollers = true

        let textView = KeyHandlingTextView()
        textView.isRichText = false
        textView.isAutomaticDashSubstitutionEnabled = false
        textView.isAutomaticDataDetectionEnabled = false
        textView.isAutomaticLinkDetectionEnabled = false
        textView.isAutomaticQuoteSubstitutionEnabled = false
        textView.isAutomaticSpellingCorrectionEnabled = false
        textView.isContinuousSpellCheckingEnabled = false
        textView.font = NSFont.monospacedSystemFont(ofSize: 15, weight: .regular)
        textView.backgroundColor = .clear
        textView.insertionPointColor = .labelColor
        textView.textContainerInset = NSSize(width: 10, height: 12)
        textView.delegate = context.coordinator
        textView.string = text
        textView.onKeyDown = { event in
            let keyEvent = KeyPressEvent(
                key: keyName(for: event),
                shift: event.modifierFlags.contains(.shift),
                control: event.modifierFlags.contains(.control),
                option: event.modifierFlags.contains(.option),
                command: event.modifierFlags.contains(.command)
            )
            return onKeyPress(keyEvent)
        }

        scrollView.documentView = textView
        context.coordinator.textView = textView
        context.coordinator.updateSelection(cursorUTF8: cursorIndex, selection: selection)
        return scrollView
    }

    func updateNSView(_ nsView: NSScrollView, context: Context) {
        guard let textView = context.coordinator.textView else {
            return
        }

        context.coordinator.onTextChange = onTextChange
        context.coordinator.onCursorChange = onCursorChange
        context.coordinator.onKeyPress = onKeyPress

        if textView.string != text {
            context.coordinator.isProgrammaticUpdate = true
            textView.string = text
            context.coordinator.isProgrammaticUpdate = false
        }

        context.coordinator.updateSelection(cursorUTF8: cursorIndex, selection: selection)
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(
            onTextChange: onTextChange,
            onCursorChange: onCursorChange,
            onKeyPress: onKeyPress
        )
    }

    private func keyName(for event: NSEvent) -> String {
        switch event.keyCode {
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
            return event.charactersIgnoringModifiers ?? ""
        }
    }

    final class Coordinator: NSObject, NSTextViewDelegate {
        var onTextChange: (String, Int) -> Void
        var onCursorChange: (Int) -> Void
        var onKeyPress: (KeyPressEvent) -> Bool
        weak var textView: KeyHandlingTextView?
        var isProgrammaticUpdate = false

        init(
            onTextChange: @escaping (String, Int) -> Void,
            onCursorChange: @escaping (Int) -> Void,
            onKeyPress: @escaping (KeyPressEvent) -> Bool
        ) {
            self.onTextChange = onTextChange
            self.onCursorChange = onCursorChange
            self.onKeyPress = onKeyPress
        }

        func textDidChange(_ notification: Notification) {
            guard !isProgrammaticUpdate, let textView else {
                return
            }
            let cursor = utf8Offset(for: textView.selectedRange().location, in: textView.string)
            onTextChange(textView.string, cursor)
        }

        func textViewDidChangeSelection(_ notification: Notification) {
            guard !isProgrammaticUpdate, let textView else {
                return
            }
            let cursor = utf8Offset(for: textView.selectedRange().location, in: textView.string)
            onCursorChange(cursor)
        }

        func updateSelection(cursorUTF8: Int, selection: EditorSelection?) {
            guard let textView else {
                return
            }

            let range: NSRange
            if let selection {
                let start = min(selection.start, selection.end)
                let end = max(selection.start, selection.end)
                let startUTF16 = utf16Offset(forUTF8Offset: start, in: textView.string)
                let endUTF16 = utf16Offset(forUTF8Offset: end, in: textView.string)
                range = NSRange(location: startUTF16, length: max(0, endUTF16 - startUTF16))
            } else {
                let location = utf16Offset(forUTF8Offset: cursorUTF8, in: textView.string)
                range = NSRange(location: location, length: 0)
            }

            if textView.selectedRange() != range {
                isProgrammaticUpdate = true
                textView.setSelectedRange(range)
                textView.scrollRangeToVisible(range)
                isProgrammaticUpdate = false
            }
        }

        private func utf8Offset(for utf16Offset: Int, in content: String) -> Int {
            let utf16View = content.utf16
            let clamped = max(0, min(utf16Offset, utf16View.count))
            let utf16Index = utf16View.index(utf16View.startIndex, offsetBy: clamped)
            guard let scalarIndex = String.Index(utf16Index, within: content) else {
                return content.utf8.count
            }
            return content.utf8.distance(from: content.utf8.startIndex, to: scalarIndex.samePosition(in: content.utf8) ?? content.utf8.endIndex)
        }

        private func utf16Offset(forUTF8Offset utf8Offset: Int, in content: String) -> Int {
            let clamped = max(0, min(utf8Offset, content.utf8.count))
            if clamped == content.utf8.count {
                return content.utf16.count
            }

            let utf8View = content.utf8
            var currentOffset = clamped
            while currentOffset >= 0 {
                let utf8Index = utf8View.index(utf8View.startIndex, offsetBy: currentOffset)
                if let stringIndex = String.Index(utf8Index, within: content) {
                    return content.utf16.distance(from: content.utf16.startIndex, to: stringIndex.samePosition(in: content.utf16) ?? content.utf16.endIndex)
                }
                if currentOffset == 0 {
                    break
                }
                currentOffset -= 1
            }

            return 0
        }
    }
}

final class KeyHandlingTextView: NSTextView {
    var onKeyDown: ((NSEvent) -> Bool)?

    override func keyDown(with event: NSEvent) {
        let start = CFAbsoluteTimeGetCurrent()
        let consumed = onKeyDown?(event) == true
        let elapsedMilliseconds = (CFAbsoluteTimeGetCurrent() - start) * 1000
        if elapsedMilliseconds > 12 {
            NSLog("Key handling exceeded 12ms: %.2f ms", elapsedMilliseconds)
        }

        if consumed {
            return
        }
        super.keyDown(with: event)
    }
}
