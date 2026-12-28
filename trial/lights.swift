import AppKit
import ObjectiveC

// Trial only: who moves the window buttons when the title changes, and which way of keeping them in place holds.
let mode = CommandLine.arguments.dropFirst().first ?? "none"
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let win = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 600), styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
win.titlebarAppearsTransparent = true
win.titleVisibility = .hidden
win.title = "mzLab"
let Y: CGFloat = 21.5, LEFT: CGFloat = 24
var log = false, busy = false, moves = 0, turns = 0
func buttons() -> [NSView] { [.closeButton, .miniaturizeButton, .zoomButton].compactMap { win.standardWindowButton($0) } }
func at() -> String {
  buttons().map { b in let r = b.convert(b.bounds, to: nil); return "\(r.midX),\(win.frame.height - r.midY)" }.joined(separator: " ") + " holder \(buttons()[0].superview!.superview!.frame)"
}
func place() {
  if busy || win.styleMask.contains(.fullScreen) { return }
  busy = true; defer { busy = false }
  let all = buttons(), bar = all[0].superview!, holder = bar.superview!
  let step = all[1].frame.minX - all[0].frame.minX, w = all[0].frame.width, tall = 2 * Y
  var h = holder.frame
  if abs(h.height - tall) > 0.25 || abs(h.minY - (win.frame.height - tall)) > 0.25 { h.size.height = tall; h.origin.y = win.frame.height - tall; holder.frame = h; moves += 1 }
  for (i, b) in all.enumerated() {
    let p = bar.convert(NSPoint(x: LEFT + CGFloat(i) * step + w / 2, y: win.frame.height - Y), from: nil)
    let to = NSPoint(x: p.x - w / 2, y: p.y - b.frame.height / 2)
    if abs(b.frame.minX - to.x) > 0.25 || abs(b.frame.minY - to.y) > 0.25 { b.setFrameOrigin(to); moves += 1 }
  }
}
func swap(_ s: Selector, _ make: (IMP) -> Any) {
  let m = class_getInstanceMethod(NSView.self, s)!; let old = method_getImplementation(m)
  method_setImplementation(m, imp_implementationWithBlock(make(old)))
}
func name(_ v: NSView) -> String? {
  let all = buttons(); if let i = all.firstIndex(where: { $0 === v }) { return "button\(i)" }
  if all.first?.superview === v { return "bar" }; if all.first?.superview?.superview === v { return "holder" }; return nil
}
func say(_ what: String, _ v: NSView, _ to: Any) {
  guard log, let n = name(v) else { return }
  print("   turn \(turns) \(n) \(what) \(to) busy=\(busy)")
  if !busy { for s in Thread.callStackSymbols.dropFirst(3).prefix(14) { print("        " + s.split(separator: " ", maxSplits: 3, omittingEmptySubsequences: true).suffix(1).joined()) } }
}
swap(#selector(setter: NSView.frame)) { old in let f = unsafeBitCast(old, to: (@convention(c) (NSView, Selector, NSRect) -> Void).self)
  return { v, r in say("setFrame", v, r); f(v, #selector(setter: NSView.frame), r) } as @convention(block) (NSView, NSRect) -> Void }
swap(#selector(NSView.setFrameOrigin(_:))) { old in let f = unsafeBitCast(old, to: (@convention(c) (NSView, Selector, NSPoint) -> Void).self)
  return { v, p in say("setFrameOrigin", v, p); f(v, #selector(NSView.setFrameOrigin(_:)), p) } as @convention(block) (NSView, NSPoint) -> Void }

if mode == "notes" || mode == "both" {
  for v in [buttons()[0], buttons()[0].superview!.superview!] {
    v.postsFrameChangedNotifications = true
    NotificationCenter.default.addObserver(forName: NSView.frameDidChangeNotification, object: v, queue: nil) { _ in if log && !busy { print("   turn \(turns) note of \(name(v) ?? "?")") }; place() }
  }
}
// before the drawing of the turn is handed over (Core Animation commits at 2000000)
let ob = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, true, 1_999_000) { _, _ in
  if mode == "loop" || mode == "both" { let m = moves; place(); if log && moves != m { print("   turn \(turns) the loop put them back (\(moves - m))") } }
  turns += 1
}
CFRunLoopAddObserver(CFRunLoopGetMain(), ob, .commonModes)
place()
win.makeKeyAndOrderFront(nil); app.activate(ignoringOtherApps: true)
var steps: [(String, () -> Void)] = [
  ("start", {}),
  ("title", { win.title = "mzLab lights" }),
  ("title again", { win.title = "Another title, longer than the first" }),
  ("size", { win.setFrame(NSRect(x: 60, y: 60, width: 1000, height: 500), display: true) }),
  ("dark", { win.appearance = NSAppearance(named: .darkAqua); win.backgroundColor = .black }),
  ("title in the dark", { win.title = "mzLab" }),
  ("still", {}),
]
func next() {
  if steps.isEmpty { print("moves \(moves) turns \(turns)"); exit(0) }
  let (n, act) = steps.removeFirst()
  print("\(mode) | \(n): before \(at())"); log = true; let m = moves; act(); print("   at once \(at())")
  DispatchQueue.main.asyncAfter(deadline: .now() + 1) { log = false; print("\(mode) | \(n): after  \(at()) moves \(moves - m)"); next() }
}
DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { next() }
app.run()
