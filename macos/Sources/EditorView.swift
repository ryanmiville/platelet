import SwiftUI

struct EditorView: View {
    @ObservedObject var model: AppModel

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(model.mode.rawValue)
                    .font(.system(size: 11, weight: .semibold, design: .monospaced))
                    .foregroundStyle(.secondary)
                Spacer()
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)

            EditorTextView(
                text: Binding(
                    get: { model.text },
                    set: { newValue in
                        model.setTextFromUI(newValue, cursor: model.cursorIndex)
                    }
                ),
                cursorIndex: Binding(
                    get: { model.cursorIndex },
                    set: { model.cursorIndex = $0 }
                ),
                selection: Binding(
                    get: { model.selection },
                    set: { model.selection = $0 }
                ),
                onTextChange: { updatedText, cursor in
                    model.setTextFromUI(updatedText, cursor: cursor)
                },
                onCursorChange: { cursor in
                    model.setCursorFromUI(cursor)
                },
                onKeyPress: { event in
                    model.handleKeyPress(event)
                }
            )
            .padding(.horizontal, 10)
            .padding(.bottom, 12)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
