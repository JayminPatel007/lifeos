import AppKit
import SwiftUI
import Testing

@testable import LifeOSUI

private let large = CGSize(width: 2560, height: 1400)

@Test func zoomGoesInStepsBetweenTheActualSizeAndTheLargest() {
    #expect(Zoom.actualSize.larger(in: large) == Zoom(percent: 110))
    #expect(Zoom(percent: 110).smaller == .actualSize)
    #expect(Zoom.actualSize.smaller == .actualSize)
    #expect(Zoom(percent: 200).larger(in: large) == Zoom(percent: 200))
}

@Test func aKeptZoomThatIsNotASizeTakesTheNearestOne() {
    #expect(Zoom(percent: 0) == .actualSize)
    #expect(Zoom(percent: 134) == Zoom(percent: 130))
    #expect(Zoom(percent: 900) == Zoom(percent: 200))
}

@Test func aScreenLimitsZoomToWhatStillFits() {
    // A quarter more than the least room, so a step of 30 would not fit.
    let room = CGSize(width: Zoom.leastRoom.width * 1.25, height: Zoom.leastRoom.height * 2)
    #expect(Zoom.largest(in: room) == Zoom(percent: 120))
    #expect(Zoom(percent: 120).larger(in: room) == Zoom(percent: 120))
    #expect(Zoom(percent: 120).leastWindow.width <= room.width)
    // A size from a larger screen does not shrink because of asking for more.
    #expect(Zoom(percent: 150).larger(in: room) == Zoom(percent: 150))
}

/// Two buttons beside each other, each 100 wide in the points of the design.
private struct Pair: View {
    let press: (String) -> Void
    var body: some View {
        HStack(spacing: 0) {
            ForEach(["left", "right"], id: \.self) { name in
                Button { press(name) } label: { Color.gray.frame(width: 100, height: 50) }.buttonStyle(.plain)
            }
        }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

@MainActor @Test func aClickLandsOnWhatIsShownThereAtEverySize() {
    NSApplication.shared.setActivationPolicy(.prohibited)
    for (percent, x, expected) in [(100, 150.0, "right"), (200, 150.0, "left"), (200, 300.0, "right")] {
        var pressed: [String] = []
        let shown = Magnified<Pair>.Shown()
        shown.zoom = Zoom(percent: percent)
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 1920, height: 1200), styleMask: [], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: Magnified(shown: shown, content: Pair { pressed.append($0) }))
        // SwiftUI takes clicks only in a window that is open. This one is off the screen.
        window.setFrameOrigin(CGPoint(x: -9000, y: -9000))
        window.orderBack(nil)
        defer { window.close() }
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
        for type in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            window.sendEvent(
                NSEvent.mouseEvent(
                    with: type, location: CGPoint(x: x, y: window.frame.height - 25), modifierFlags: [], timestamp: 0,
                    windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!)
        }
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
        #expect(pressed == [expected])
    }
}
