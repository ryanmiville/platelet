import AppKit

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private var panelController: FloatingPanelController?
    private var hotkeyManager: HotkeyManager?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.accessory)

        let model = AppModel()
        let panelController = FloatingPanelController(model: model)
        let hotkeyManager = HotkeyManager()

        hotkeyManager.registerOptionN {
            panelController.toggle()
        }

        self.panelController = panelController
        self.hotkeyManager = hotkeyManager
    }
}
