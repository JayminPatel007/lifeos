import LifeOSDomain
import SwiftUI

/// Day: what do I do now, and what is it for? `docs/design.md` section 9.1.
struct DayScreen: View {
    @Environment(\.theme) private var theme
    @Bindable var store: DayStore

    var body: some View {
        VStack(spacing: 0) {
            TimeStrip(store: store)
            if store.isUnreachable { offlineBar }
            DayHeader(store: store)
            if let snapshot = store.snapshot, let plan = store.plan {
                content(snapshot, plan)
                DayFooter(store: store, snapshot: snapshot)
            } else if let reason = store.loadFailure {
                VStack(spacing: 10) {
                    Text("Could not load this day’s Actions").type(22, 650)
                    Text(reason).type(15).foregroundStyle(theme.text2)
                    TextButton(title: "Try again") { Task { await store.load() } }
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                Spacer()
            }
        }
    }

    private var offlineBar: some View {
        HStack(spacing: 8) {
            Icon(glyph: .warning, size: 16)
            Text("Server unreachable.").type(13.5, 650)
            Text("You are looking at the last loaded data. Changes cannot be saved until it is back.")
            Spacer()
            Text("Trying again every second")
        }
        .type(13.5).padding(.horizontal, 24).frame(height: 38).background(theme.offline)
    }

    private func content(_ snapshot: DaySnapshot, _ plan: DayPlan) -> some View {
        GeometryReader { window in
            let width = window.size.width - 48
            ScrollView(.vertical) {
                ZStack(alignment: .topLeading) {
                    Canvas { context, _ in
                        let layout = DayLayout(
                            plan: plan, alignment: snapshot.alignment, entry: snapshot.entry,
                            selection: store.selection, width: width)
                        for curve in layout.curves {
                            let middle = (curve.start.x + curve.end.x) / 2
                            var path = Path()
                            path.move(to: curve.start)
                            path.addCurve(
                                to: curve.end, control1: CGPoint(x: middle, y: curve.start.y),
                                control2: CGPoint(x: middle, y: curve.end.y))
                            context.stroke(
                                path, with: .color(theme.hue(curve.hue).opacity(curve.opacity)), lineWidth: curve.width)
                        }
                    }
                    .accessibilityHidden(true)
                    HStack(alignment: .top, spacing: DayLayout.curveGap) {
                        list(snapshot, plan)
                        cards(plan)
                    }
                }
                .frame(width: width, alignment: .topLeading)
                .frame(minHeight: window.size.height, alignment: .topLeading)
                .padding(.horizontal, 24)
            }
            .scrollIndicators(.never)
        }
    }

    private func list(_ snapshot: DaySnapshot, _ plan: DayPlan) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            if plan.sections.isEmpty {
                Text("Nothing planned for this day.").type(13.5).foregroundStyle(theme.text3).padding(8)
            }
            ForEach(plan.sections, id: \.kind) { section in
                HStack(spacing: 8) {
                    if section.kind == .success {
                        Icon(glyph: .star, filled: true).foregroundStyle(theme.star).offset(y: 2.25)
                    }
                    Text(section.title).type(13.5, 650)
                    Text(section.count).type(13.5).foregroundStyle(theme.text3)
                }
                .frame(height: 18).padding(.leading, 8).padding(.bottom, 4)
                .frame(height: DayLayout.rowHeight, alignment: .bottom)
                .accessibilityElement(children: .combine)
                ForEach(section.actions) { ActionRow(store: store, snapshot: snapshot, action: $0) }
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
    }

    private func cards(_ plan: DayPlan) -> some View {
        let selected = store.selection.flatMap { id in plan.actions.first { $0.id == id } }
        let hot = selected.flatMap { store.snapshot?.alignment.goal(servedBy: $0)?.id }
        return VStack(spacing: DayLayout.cardSpacing) {
            ForEach(plan.cards) { GoalCardView(card: $0, isHot: $0.id == hot, openDay: store.day) }
            ForEach(plan.withoutGoal) { aspiration in
                VStack(alignment: .leading, spacing: 2) {
                    Text(aspiration.title).type(12).foregroundStyle(theme.text2).frame(height: 15)
                    Text("No active Goal").type(13.5).foregroundStyle(theme.attention).frame(height: 18)
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 15.5)
                .frame(height: DayLayout.shortCardHeight)
                .modifier(DryOutline())
                .accessibilityElement(children: .combine)
            }
        }
        .padding(.top, DayLayout.cardsTop)
        .frame(width: DayLayout.cardWidth)
    }
}

private struct DryOutline: ViewModifier {
    @Environment(\.theme) private var theme
    func body(content: Content) -> some View {
        content.overlay {
            RoundedRectangle(cornerRadius: 10)
                .strokeBorder(theme.attention, style: StrokeStyle(lineWidth: 1.5, dash: [4.5, 3]))
        }
    }
}

// MARK: Header

private struct DayHeader: View {
    @Environment(\.theme) private var theme
    @Bindable var store: DayStore

    var body: some View {
        HStack(spacing: 8) {
            IconButton(name: "Day before", glyph: .left) { store.open(store.day.adding(-1)) }
            Text(store.day.long(today: store.today)).type(20, 650).fixedSize()
            IconButton(name: "Day after", glyph: .right) { store.open(store.day.adding(1)) }
            if store.day != store.today {
                TextButton(title: "Back to today") { store.open(store.today) }
            }
            if store.day < store.today {
                Text(store.snapshot?.entry.reflection ?? "").type(15).foregroundStyle(theme.text2)
                    .lineLimit(1).padding(.leading, 14)
            } else {
                newAction.padding(.leading, 14)
            }
            if let failure = store.failure, failure.action == nil, !store.isUnreachable {
                Text(failure.message).type(13.5).foregroundStyle(theme.error).lineLimit(1)
            }
            Spacer(minLength: 0)
            if let plan = store.plan, let alignment = store.snapshot?.alignment {
                let serving = plan.actions.count { alignment.goal(servedBy: $0) != nil }
                Text("\(serving) of \(plan.actions.count) serve a Goal").type(13.5)
                    .foregroundStyle(theme.text2).fixedSize()
            }
        }
        .padding(.horizontal, 24)
        .frame(height: 53)
        .overlay(alignment: .top) { theme.line.frame(height: 1).offset(y: -1) }
        .padding(.top, 1)
    }

    private var newAction: some View {
        let projects = store.snapshot?.alignment.projects.filter(\.isActive) ?? []
        return HStack(spacing: 11) {
            Icon(glyph: .plus).foregroundStyle(theme.text3)
            TextField("New Action", text: $store.draftTitle, prompt: Text("New Action").foregroundStyle(theme.text3))
                .textFieldStyle(.plain).type(13.5).foregroundStyle(theme.text)
                .onSubmit { Task { await store.addAction() } }
                .accessibilityLabel("New Action")
            Select(name: "Priority", chosen: store.draftPriority.name) {
                ForEach(Priority.allCases, id: \.self) { priority in
                    Button(priority.name) { store.draftPriority = priority }
                }
            }
            Select(name: "Project", chosen: projects.first { $0.id == store.draftProject }?.title ?? "No project") {
                Button("No project") { store.draftProject = nil }
                ForEach(projects) { project in Button(project.title) { store.draftProject = project.id } }
            }
        }
        .padding(.horizontal, 12).frame(width: 400, height: 36)
        .background(theme.raised, in: .rect(cornerRadius: 8))
        .disabled(store.isUnreachable)
    }
}

/// The small select inside the New Action field.
private struct Select<Items: View>: View {
    @Environment(\.theme) private var theme
    let name: String
    let chosen: String
    @ViewBuilder let items: Items
    var body: some View {
        Menu { items } label: {
            HStack(spacing: 0) {
                Text(chosen).type(13.5).lineLimit(1).truncationMode(.tail)
                Icon(glyph: .down).padding(.leading, 3)
            }
            .foregroundStyle(theme.text2).contentShape(.rect)
        }
        .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden)
        .frame(maxWidth: 130).fixedSize()
        .accessibilityLabel(name).accessibilityValue(chosen)
    }
}

// MARK: Rows

private struct ActionRow: View {
    @Environment(\.theme) private var theme
    let store: DayStore
    let snapshot: DaySnapshot
    let action: Action

    private var isSelected: Bool { store.selection == action.id }
    private var goal: Goal? { snapshot.alignment.goal(servedBy: action) }

    var body: some View {
        VStack(spacing: 0) {
            Hovering { hovering in
                HStack(spacing: 11) {
                    Checkbox(
                        name: "Complete \(action.title.text)", isOn: action.isDone,
                        isSaving: store.saving.contains(action.id)
                    ) { Task { await store.toggleDone(action) } }
                    .disabled(store.isUnreachable)
                    star
                    title
                    if action.isOverdue(on: store.today) {
                        Text(action.doDate.short).type(13.5).foregroundStyle(theme.attention)
                    }
                    if snapshot.day == store.today, !action.isDone, !store.isUnreachable, isSelected || hovering { menu }
                    trailing
                    Circle().fill(theme.hue(goal.flatMap { snapshot.alignment.hue(of: $0.aspiration) }))
                        .frame(width: 10, height: 10)
                }
                .padding(.leading, 8)
                .frame(height: DayLayout.rowHeight)
                .background(
                    isSelected ? theme.raised : hovering ? theme.panel : .clear, in: .rect(cornerRadius: 6))
            }
        }
        .overlay(alignment: .bottomLeading) {
            if let failure = store.failure, failure.action == action.id {
                Text(failure.message).type(12.5).foregroundStyle(theme.error)
                    .padding(.horizontal, 6).background(theme.bg, in: .rect(cornerRadius: 4))
                    .padding(.leading, 56).offset(y: 14)
            }
        }
        .zIndex(store.failure?.action == action.id ? 1 : 0)
    }

    private var title: some View {
        Button { store.selection = action.id } label: {
            Text(action.title.text).type(13.5, action.isDone ? 400 : 500)
                .strikethrough(action.isDone)
                .foregroundStyle(action.isDone ? theme.text3 : theme.text)
                .lineLimit(1).truncationMode(.tail)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(action.title.text)
        .accessibilityLabel(
            [action.title.text, action.priority.name, goal.map { "serves \($0.title)" }]
                .compactMap { $0 }.joined(separator: ", "))
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }

    @ViewBuilder private var star: some View {
        let isOn = snapshot.entry.isStarred(action.id)
        if action.doDate == snapshot.day, snapshot.day == store.today {
            Button { Task { await store.toggleStar(action) } } label: {
                Icon(glyph: .star, size: 15, filled: isOn).foregroundStyle(isOn ? theme.star : theme.text3)
                    .frame(width: 16).contentShape(.rect)
            }
            .buttonStyle(.plain).disabled(store.isUnreachable)
            .accessibilityLabel("Star \(action.title.text)").accessibilityValue(isOn ? "on" : "off")
        } else {
            Color.clear.frame(width: 16, height: 16)
        }
    }

    private var menu: some View {
        Menu {
            Button("Move to tomorrow") { Task { await store.move(action, to: store.today.adding(1)) } }
            Button("Move to next Monday") { Task { await store.move(action, to: store.today.monday.adding(7)) } }
        } label: {
            Icon(glyph: .dots).foregroundStyle(theme.text)
                .frame(width: 24, height: 22).background(theme.bg, in: .rect(cornerRadius: 5))
        }
        .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden).fixedSize()
        .accessibilityLabel("More for \(action.title.text)")
    }

    private var trailing: some View {
        Group {
            if store.saving.contains(action.id) {
                Text("Saving…").type(12.5).foregroundStyle(theme.text2)
            } else {
                Text(action.priority.name).type(12.5, 600).foregroundStyle(
                    action.priority == .urgent
                        ? theme.error : action.priority == .scheduled ? theme.attention : theme.text2)
            }
        }
        .frame(width: 66, alignment: .trailing)
    }
}

// MARK: Goal cards

private struct GoalCardView: View {
    @Environment(\.theme) private var theme
    let card: DayPlan.GoalCard
    let isHot: Bool
    let openDay: Day

    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(card.aspiration.title).type(12).foregroundStyle(theme.text2).frame(height: 15)
                Text(card.goal.title).type(14.5, 650).frame(height: 18)
                Text(card.status).type(13.5).foregroundStyle(card.isDry ? theme.attention : theme.text2)
                    .frame(height: 18)
            }
            .lineLimit(1).truncationMode(.tail)
            .frame(maxWidth: .infinity, alignment: .leading)
            VStack(alignment: .trailing, spacing: 6) {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Text("\(card.daysToTarget)").type(20, 700)
                    Text("days to target").type(12).foregroundStyle(theme.text2)
                }.fixedSize().frame(height: 24)
                HStack(spacing: 3) {
                    ForEach(card.squares.indices, id: \.self) { index in
                        square(card.squares[index], isOpenDay: index == openDay.weekday)
                    }
                }
            }
        }
        .padding(.horizontal, 15.5)
        .frame(width: DayLayout.cardWidth, height: DayLayout.cardHeight)
        .background {
            if !card.isDry {
                RoundedRectangle(cornerRadius: 10).fill(theme.card(card.hue))
                    .strokeBorder(isHot ? theme.hue(card.hue) : theme.edge(card.hue), lineWidth: 1.5)
            }
        }
        .modifier(OptionalDry(isDry: card.isDry))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(
            "\(card.goal.title), \(card.aspiration.title), \(card.status), \(card.daysToTarget) days to target")
    }

    private struct OptionalDry: ViewModifier {
        let isDry: Bool
        func body(content: Content) -> some View {
            if isDry { content.modifier(DryOutline()) } else { content }
        }
    }

    private func square(_ square: DayPlan.Square, isOpenDay: Bool) -> some View {
        let shape = RoundedRectangle(cornerRadius: 3)
        let fill: Color =
            switch square {
            case .empty: theme.raised
            case .planned: .clear
            case .done(1): theme.edge(card.hue)
            case .done(2): theme.strong(card.hue)
            case .done: theme.hue(card.hue)
            }
        return shape.fill(fill)
            .overlay { if square == .planned { shape.strokeBorder(theme.hue(card.hue), lineWidth: 1.5) } }
            .overlay {
                if isOpenDay {
                    RoundedRectangle(cornerRadius: 5.5).strokeBorder(theme.text, lineWidth: 1.5).padding(-2.5)
                }
            }
            .frame(width: 12, height: 12)
    }
}

// MARK: Footer

private struct DayFooter: View {
    @Environment(\.theme) private var theme
    @Bindable var store: DayStore
    let snapshot: DaySnapshot

    var body: some View {
        HStack(spacing: 20) {
            if store.day > store.today {
                Text("Trackers open on the day.").foregroundStyle(theme.text3)
                Spacer()
            } else {
                Text("End of day").type(13.5, 650).foregroundStyle(theme.text)
                // Three when there are more than four, as in the design.
                ForEach(snapshot.trackers.prefix(snapshot.trackers.count > 4 ? 3 : 4)) { tracker in
                    HStack(spacing: 8) {
                        Text(tracker.name).fixedSize()
                        if store.day == store.today { input(tracker) } else { value(tracker) }
                    }
                }
                if store.day == store.today { reflection } else { Spacer() }
            }
        }
        .type(13.5).foregroundStyle(theme.text2)
        .padding(.horizontal, 24)
        .frame(height: 57)
        .background(theme.panel)
        .padding(.top, 1)
        .background(theme.line)
        .disabled(store.isUnreachable)
    }

    private var reflection: some View {
        TextField(
            "Reflection", text: $store.draftReflection,
            prompt: Text("How did today go?").foregroundStyle(theme.text3)
        )
        .textFieldStyle(.plain).foregroundStyle(theme.text)
        .onSubmit { Task { await store.saveReflection() } }
        .accessibilityLabel("Reflection")
        .padding(.horizontal, 12).frame(height: 32)
        .background(theme.raised, in: .rect(cornerRadius: 7))
    }

    @ViewBuilder private func input(_ tracker: Tracker) -> some View {
        switch tracker.kind {
        case .number(let unit, let decimals):
            let error = store.trackerErrors[tracker.id]
            HStack(spacing: 5) {
                TextField(
                    tracker.name,
                    text: Binding(
                        get: { store.draftNumbers[tracker.id] ?? "" }, set: { store.draftNumbers[tracker.id] = $0 }),
                    prompt: Text(decimals == 0 ? "0" : "0." + String(repeating: "0", count: decimals))
                        .foregroundStyle(theme.text3)
                )
                .textFieldStyle(.plain).multilineTextAlignment(.trailing).foregroundStyle(theme.text)
                .onSubmit { Task { await store.saveNumber(tracker, decimals: decimals) } }
                .accessibilityLabel(tracker.name)
                .padding(.horizontal, 7).frame(width: 46, height: 26)
                .background(theme.raised, in: .rect(cornerRadius: 5))
                .overlay {
                    if error != nil { RoundedRectangle(cornerRadius: 5).strokeBorder(theme.error, lineWidth: 1.5) }
                }
                Text(error ?? unit).foregroundStyle(error == nil ? theme.text2 : theme.error).fixedSize()
            }
        case .scale:
            let point = if case .scale(let point) = snapshot.values[tracker.id] { point } else { 0 }
            HStack(spacing: 4) {
                ForEach(1...5, id: \.self) { n in
                    Button { Task { await store.record(.scale(n), for: tracker) } } label: {
                        Circle().fill(n <= point ? theme.accent : .clear)
                            .strokeBorder(n <= point ? theme.accent : theme.text3, lineWidth: 1)
                            .frame(width: 15, height: 15).contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("\(tracker.name) \(n)").accessibilityAddTraits(n == point ? .isSelected : [])
                }
            }
        case .yesNo:
            let answer: Bool? = if case .yesNo(let yes) = snapshot.values[tracker.id] { yes } else { nil }
            SegmentedControl(
                segments: [(true, "Yes"), (false, "No")], chosen: answer, size: .small, name: tracker.name
            ) { yes in Task { await store.record(.yesNo(yes), for: tracker) } }
        }
    }

    private func value(_ tracker: Tracker) -> some View {
        let text =
            switch (snapshot.values[tracker.id], tracker.kind) {
            case (.number(let n), .number(let unit, _)): "\(n) \(unit)"
            case (.scale(let n), _): "\(n) of 5"
            case (.yesNo(let yes), _): yes ? "Yes" : "No"
            default: "–"
            }
        return Text(text).type(13.5, 650).foregroundStyle(theme.text).fixedSize()
    }
}
