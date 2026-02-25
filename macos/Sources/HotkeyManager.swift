import AppKit

@MainActor
final class HotkeyManager {
    private var globalMonitor: Any?
    private var localMonitor: Any?

    func registerOptionN(onTrigger: @escaping () -> Void) {
        let shouldTrigger: (NSEvent) -> Bool = { event in
            guard event.charactersIgnoringModifiers?.lowercased() == "n" else {
                return false
            }
            guard event.modifierFlags.contains(.option) else {
                return false
            }
            return true
        }

        let handler: (NSEvent) -> Void = { event in
            if shouldTrigger(event) {
                onTrigger()
            }
        }

        globalMonitor = NSEvent.addGlobalMonitorForEvents(matching: .keyDown, handler: handler)
        localMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            if shouldTrigger(event) {
                onTrigger()
                return nil
            }
            return event
        }
    }
}
