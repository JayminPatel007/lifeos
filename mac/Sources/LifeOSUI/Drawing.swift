import LifeOSDomain
import SwiftUI

/// The lines of `docs/design.md` section 7, and the sizes that Week,
/// DuoCycle, and Year share.
enum Chart {
    static let gutter: CGFloat = 230
    static let gutterLabel: CGFloat = 216
}

extension GraphicsContext {
    /// A Goal's line: solid where something is done or planned.
    func line(_ from: CGFloat, _ to: CGFloat, y: CGFloat, _ color: Color, dotted: Bool = false) {
        guard to > from else { return }
        var path = Path()
        path.move(to: CGPoint(x: from, y: y))
        path.addLine(to: CGPoint(x: to, y: y))
        stroke(
            path, with: .color(dotted ? color.opacity(0.75) : color),
            style: StrokeStyle(lineWidth: dotted ? 2 : 3, dash: dotted ? [3, 6] : []))
    }
    func tick(_ x: CGFloat, _ from: CGFloat, _ to: CGFloat, _ color: Color, width: CGFloat = 2) {
        var path = Path()
        path.move(to: CGPoint(x: x, y: from))
        path.addLine(to: CGPoint(x: x, y: to))
        stroke(path, with: .color(color), lineWidth: width)
    }
    func curve(_ start: CGPoint, _ end: CGPoint, _ color: Color, width: CGFloat) {
        let middle = (start.x + end.x) / 2
        var path = Path()
        path.move(to: start)
        path.addCurve(
            to: end, control1: CGPoint(x: middle, y: start.y), control2: CGPoint(x: middle, y: end.y))
        stroke(path, with: .color(color), lineWidth: width)
    }
    func rule(y: CGFloat, width: CGFloat, _ color: Color) {
        fill(Path(CGRect(x: 0, y: y, width: width, height: 1)), with: .color(color))
    }
    func grid(x: CGFloat, height: CGFloat, _ color: Color) {
        fill(Path(CGRect(x: x, y: 0, width: 1, height: height)), with: .color(color))
    }
    /// Now, over the full height.
    func today(x: CGFloat, height: CGFloat, _ color: Color) {
        fill(Path(CGRect(x: x - 1, y: 0, width: 2, height: height)), with: .color(color.opacity(0.85)))
    }
    /// A planned Action.
    func planned(x: CGFloat, y: CGFloat, _ color: Color, on background: Color) {
        let circle = Path(ellipseIn: CGRect(x: x - 5, y: y - 5, width: 10, height: 10))
        fill(circle, with: .color(background))
        stroke(Path(ellipseIn: CGRect(x: x - 3.75, y: y - 3.75, width: 7.5, height: 7.5)), with: .color(color), lineWidth: 2.5)
    }
}

/// Content that scrolls down, never sideways. `content` gets the width it has.
struct ScrollingContent<Content: View>: View {
    var margin: CGFloat = 24
    @ViewBuilder let content: (CGFloat) -> Content
    var body: some View {
        GeometryReader { space in
            let width = space.size.width - margin * 2
            ScrollView(.vertical) {
                content(width).frame(width: width, alignment: .topLeading).padding(.horizontal, margin)
                    .frame(minHeight: space.size.height, alignment: .topLeading)
            }
            .scrollIndicators(.never)
        }
    }
}

/// The left part of a row in Week, DuoCycle, and Year.
struct GutterLabel: View {
    @Environment(\.theme) private var theme
    let hue: Hue?
    var small = ""
    let title: String
    var status = ""
    var needsAttention = false
    let height: CGFloat
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !small.isEmpty { Text(small).type(12).foregroundStyle(theme.text2).frame(height: 16) }
            Text(title).type(13.5, 650).help(title).frame(height: 16)
            if !status.isEmpty {
                Text(status).type(12.5).foregroundStyle(needsAttention ? theme.attention : theme.text2).frame(height: 16)
            }
        }
        .lineLimit(1).truncationMode(.tail)
        .padding(.leading, 14).frame(width: Chart.gutterLabel, height: height, alignment: .leading)
        .overlay(alignment: .leading) { theme.hue(hue).frame(width: 4) }
        .accessibilityElement(children: .combine)
    }
}

/// How much there is to do beside the Action that is named, and how much of it is overdue.
struct RestOfWork: View {
    @Environment(\.theme) private var theme
    let work: OpenWork
    var isShort = false
    var body: some View {
        let rest = work.rest(isShort: isShort)
        let (more, overdue) = (Text(rest.more).foregroundStyle(theme.text3), Text(rest.overdue).foregroundStyle(theme.attention))
        if !(rest.more + rest.overdue).isEmpty { Text("\(more)\(overdue)").fixedSize() }
    }
}
