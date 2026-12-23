import AppKit
import SwiftUI

/// The app's window. It magnifies all of its content by one factor, so no screen knows about it.
public final class ZoomWindow: NSWindow {
    private let shown = Magnified<RootView>.Shown()
    private let save: (Zoom) -> Void
    /// What was asked for. A small screen can show less.
    private var chosen: Zoom
    public var zoom: Zoom { shown.zoom }

    /// `save` keeps the size for the next launch.
    public init(_ root: RootView, zoom: Zoom, save: @escaping (Zoom) -> Void) {
        (chosen, self.save) = (zoom, save)
        super.init(
            contentRect: NSRect(origin: .zero, size: RootView.windowSize),
            styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        let content = NSHostingView(rootView: Magnified(shown: shown, content: root))
        // The window can get no smaller, also when another app sizes it.
        content.sizingOptions = [.minSize]
        contentView = content
        show(min(chosen, .largest(in: room)))
        // As much as at the actual size, where the screen has the room.
        setContentSize(
            CGSize(
                width: max(min(RootView.windowSize.width * self.zoom.factor, room.width), self.zoom.leastWindow.width),
                height: max(min(RootView.windowSize.height * self.zoom.factor, room.height), self.zoom.leastWindow.height)))
        center()
        NotificationCenter.default.addObserver(
            self, selector: #selector(screenChanged), name: NSWindow.didChangeScreenNotification, object: self)
    }

    /// SwiftUI draws text at this resolution. It does not notice that the view around it is
    /// magnified, so without this the letters would be drawn small and then stretched.
    public override var backingScaleFactor: CGFloat { super.backingScaleFactor * zoom.factor }

    public var canZoomIn: Bool { zoom < zoom.larger(in: room) }
    public var canZoomOut: Bool { zoom > .actualSize }
    public func zoomIn() { choose(zoom.larger(in: room)) }
    public func zoomOut() { choose(zoom.smaller) }
    public func showActualSize() { choose(.actualSize) }

    private func choose(_ zoom: Zoom) {
        chosen = zoom
        save(zoom)
        show(zoom)
    }

    /// The window stays as it is, unless the content would no longer fit in it.
    private func show(_ zoom: Zoom) {
        let now = contentLayoutRect.size, least = zoom.leastWindow
        if now.width < least.width || now.height < least.height {
            let top = frame.maxY
            setContentSize(CGSize(width: max(now.width, least.width), height: max(now.height, least.height)))
            setFrameOrigin(CGPoint(x: frame.minX, y: top - frame.height))
            if let visible = screen?.visibleFrame {
                setFrameOrigin(
                    CGPoint(
                        x: max(visible.minX, min(frame.minX, visible.maxX - frame.width)),
                        y: max(visible.minY, min(frame.minY, visible.maxY - frame.height))))
            }
        }
        shown.zoom = zoom
        // Draws again at the new resolution.
        contentView?.viewDidChangeBackingProperties()
    }

    @objc private func screenChanged() { show(min(chosen, .largest(in: room))) }

    /// What the screen has for the content of a window.
    private var room: CGSize {
        guard let visible = (screen ?? NSScreen.main)?.visibleFrame else { return contentLayoutRect.size }
        return contentRect(forFrameRect: visible).size
    }
}

/// Lays `content` out in the points of the design, and shows it larger. SwiftUI takes care of
/// clicks, menus, and what a screen reader is told.
struct Magnified<Content: View>: View {
    @Observable final class Shown { var zoom = Zoom.actualSize }
    let shown: Shown
    let content: Content
    var body: some View {
        let factor = shown.zoom.factor, least = shown.zoom.leastWindow
        GeometryReader { space in
            content.frame(width: space.size.width / factor, height: space.size.height / factor)
                .scaleEffect(factor, anchor: .topLeading)
        }
        .frame(minWidth: least.width, minHeight: least.height)
    }
}
