import LifeOSDomain
import SwiftUI

public struct RootView: View {
    /// The size the window opens at, and its minimum.
    public static let windowSize = CGSize(width: 1200, height: 780)
    @Bindable var store: DayStore

    public init(store: DayStore) {
        Fonts.register()
        self.store = store
    }

    public var body: some View {
        let theme = store.theme
        VStack(spacing: 0) {
            NavigationBar(store: store)
            if store.zone == .focus {
                DayScreen(store: store)
            } else {
                Text("\(store.zone.rawValue) is not in the Swift app yet.").type(15).foregroundStyle(theme.text2)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .type(13.5).foregroundStyle(theme.text)
        .frame(minWidth: Self.windowSize.width, minHeight: Self.windowSize.height)
        .background(theme.bg)
        .environment(\.theme, theme)
        .environment(\.colorScheme, theme.isDark ? .dark : .light)
    }
}

private struct NavigationBar: View {
    @Environment(\.theme) private var theme
    let store: DayStore

    var body: some View {
        HStack(spacing: 24) {
            Text("LifeOS").type(15, 700).padding(.trailing, 6)
            ForEach(DayStore.Zone.allCases, id: \.self) { zone in
                let isOn = zone == store.zone
                Button { store.zone = zone } label: {
                    Text(zone.rawValue).type(14, isOn ? 650 : 500)
                        .foregroundStyle(isOn ? theme.text : theme.text2)
                        .frame(height: 48).contentShape(.rect)
                }
                .buttonStyle(.plain).accessibilityAddTraits(isOn ? .isSelected : [])
            }
            Spacer(minLength: 0)
            SegmentedControl(
                segments: ["Day", "Week", "DuoCycle", "Year"].map { ($0, $0) },
                chosen: store.zone == .focus ? "Day" : nil, size: .large
            ) { store.zone = $0 == "Day" ? .focus : .cycles }
        }
        .padding(.horizontal, 24).frame(height: 48)
    }
}

/// The days of the DuoCycle, and how many are left.
struct TimeStrip: View {
    @Environment(\.theme) private var theme
    let store: DayStore

    var body: some View {
        let cycle = store.snapshot?.duoCycle
        HStack(spacing: 0) {
            HStack(spacing: 11) {
                Text("\(cycle?.daysLeft(after: store.today) ?? 0)").type(46, 700).kerning(-1.5)
                    .frame(height: 46).fixedSize()
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(cycle == nil ? ["DuoCycles", "under way"] : ["days left", "in this DuoCycle"], id: \.self) {
                        Text($0).frame(height: 16)
                    }
                }
                .foregroundStyle(theme.text2).fixedSize()
            }
            .accessibilityElement(children: .combine)
            .frame(width: 230, alignment: .leading)
            HStack(spacing: 0) {
                ForEach(0..<DuoCycle.weeks, id: \.self) { index in week(cycle?.weekStarts[index], index) }
            }
        }
        .padding(EdgeInsets(top: 4, leading: 24, bottom: 10, trailing: 24))
        .frame(height: 70)
    }

    private func week(_ start: Day?, _ index: Int) -> some View {
        let isCurrent = start == store.today.monday
        return VStack(alignment: .leading, spacing: 7) {
            HStack(spacing: 2) {
                ForEach(0..<7, id: \.self) { offset in
                    if let day = start?.adding(offset) {
                        cell(day).zIndex(day == store.today ? 1 : 0)
                    } else {
                        RoundedRectangle(cornerRadius: 2).strokeBorder(theme.text3, lineWidth: 1).frame(height: 20)
                    }
                }
            }
            Text(isCurrent ? "This week" : start?.short ?? (index == 0 ? "Pick a Monday" : " "))
                .type(12, isCurrent ? 650 : 400).foregroundStyle(isCurrent ? theme.text : theme.text3)
                .fixedSize().frame(height: 16)
        }
        .padding(.trailing, 6).frame(maxWidth: .infinity, alignment: .leading)
    }

    private func cell(_ day: Day) -> some View {
        let isToday = day == store.today
        return Button { store.open(day) } label: {
            RoundedRectangle(cornerRadius: isToday ? 3 : 2)
                .fill(isToday ? theme.text : day < store.today ? theme.gone : theme.text2)
                .background {
                    if isToday {
                        RoundedRectangle(cornerRadius: 7).fill(theme.text).padding(-4)
                        RoundedRectangle(cornerRadius: 5).fill(theme.bg).padding(-2)
                    }
                }
                .overlay {
                    if day == store.day, !isToday {
                        RoundedRectangle(cornerRadius: 5).strokeBorder(theme.text, lineWidth: 2).padding(-3)
                    }
                }
                .frame(height: 20).contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Open \(day.long(today: store.today))")
    }
}
