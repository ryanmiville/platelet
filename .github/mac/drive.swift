// Drives the real app on a Mac that nobody sits at (.github/workflows/mac.yml): finds its window,
// and moves, drags and types as a person would. Prints what it sees; the workflow judges.
//
//   drive window <owner>             x y w h of the owner's front window, or "none"
//   drive front                      the frontmost app
//   drive move <x> <y>
//   drive click <x> <y>
//   drive drag <x> <y> <x2> <y2>
//   drive key <code> [cmd,alt,shift,ctrl]
import AppKit

let args = Array(CommandLine.arguments.dropFirst())
func at(_ i: Int) -> CGFloat { CGFloat(Double(args[i])!) }
func pause(_ s: Double) { Thread.sleep(forTimeInterval: s) }

func mouse(_ type: CGEventType, _ p: CGPoint) {
    let event = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: p, mouseButton: .left)!
    event.setIntegerValueField(.mouseEventClickState, value: 1)
    event.post(tap: .cghidEventTap)
}

switch args.first {
case "window":
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
    let mine = all.filter { $0[kCGWindowOwnerName as String] as? String == args[1] }
    for w in mine {
        let b = w[kCGWindowBounds as String] as! [String: CGFloat]
        guard b["Width"]! > 100, b["Height"]! > 100 else { continue }
        print(Int(b["X"]!), Int(b["Y"]!), Int(b["Width"]!), Int(b["Height"]!))
        exit(0)
    }
    print("none")
case "front":
    print(NSWorkspace.shared.frontmostApplication?.localizedName ?? "none")
case "move":
    mouse(.mouseMoved, CGPoint(x: at(1), y: at(2)))
case "click":
    let p = CGPoint(x: at(1), y: at(2))
    mouse(.mouseMoved, p); pause(0.1)
    mouse(.leftMouseDown, p); pause(0.05)
    mouse(.leftMouseUp, p)
case "drag":
    let from = CGPoint(x: at(1), y: at(2)), to = CGPoint(x: at(3), y: at(4))
    mouse(.mouseMoved, from); pause(0.2)
    mouse(.leftMouseDown, from); pause(0.2)
    for i in 1...20 {
        let t = CGFloat(i) / 20
        mouse(.leftMouseDragged, CGPoint(x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t))
        pause(0.02)
    }
    pause(0.2)
    mouse(.leftMouseUp, to)
case "key":
    let names: [String: CGEventFlags] = ["cmd": .maskCommand, "alt": .maskAlternate, "shift": .maskShift, "ctrl": .maskControl]
    let flags = args.count > 2 ? args[2].split(separator: ",").reduce(CGEventFlags()) { $0.union(names[String($1)]!) } : []
    for down in [true, false] {
        let event = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(args[1])!, keyDown: down)!
        event.flags = flags
        event.post(tap: .cghidEventTap)
        pause(0.03)
    }
default:
    print("drive: window, front, move, click, drag or key")
    exit(2)
}
pause(0.05)
