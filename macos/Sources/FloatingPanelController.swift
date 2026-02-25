import AppKit
import SwiftUI

@MainActor
final class FloatingPanelController {
    private let panel: NSPanel
    private var didPresentOnce = false

    var isVisible: Bool {
        panel.isVisible
    }

    init(model: AppModel) {
        panel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 600, height: 800),
            styleMask: [.titled, .closable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )

        panel.level = .floating
        panel.isReleasedWhenClosed = false
        panel.titleVisibility = .hidden
        panel.titlebarAppearsTransparent = true
        panel.isMovableByWindowBackground = true
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]

        panel.contentView = NSHostingView(rootView: EditorView(model: model))
    }

    func toggle() {
        if panel.isVisible {
            panel.orderOut(nil)
            return
        }

        NSApp.activate(ignoringOtherApps: true)
        if !didPresentOnce {
            panel.center()
            didPresentOnce = true
        }
        panel.makeKeyAndOrderFront(nil)
    }
}
