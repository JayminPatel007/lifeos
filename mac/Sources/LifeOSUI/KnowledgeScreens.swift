import LifeOSDomain
import SwiftUI

/// The tabs of the Knowledge zone, then one of its screens.
struct KnowledgeScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore

    var body: some View {
        if let life = store.life, let knowledge = store.knowledge {
            VStack(spacing: 0) {
                HStack(spacing: 6) {
                    tab("Topics", life.topics.count, .topics, isOn: isTopics)
                    tab("NeuroBits", knowledge.neuroBits.count, .neuroBits, isOn: store.place == .neuroBits)
                    tab("People", knowledge.people.count, .people, isOn: store.place == .people)
                    let notables = life.notables.count { $0.markedOn.year == remembered }
                    tab("Remembrance", notables, .remembrance(store.today.year), isOn: isRemembrance)
                    Spacer()
                    SearchField(store: store).padding(.trailing, 6)
                    adder(life)
                }
                .padding(EdgeInsets(top: 6, leading: 24, bottom: 10, trailing: 24)).frame(height: 57)
                .padding(.bottom, 1).overlay(alignment: .bottom) { theme.line.frame(height: 1) }
                if store.isSearching { SearchResults(store: store, life: life) } else { screen(life, knowledge) }
            }
        } else {
            Unloaded(store: store, what: "what you know") { BlockSkeleton() }
        }
    }

    private var isTopics: Bool {
        switch store.place {
        case .topics, .topic: true
        default: false
        }
    }
    private var remembered: Int { if case .remembrance(let year) = store.place { year } else { store.today.year } }
    private var isRemembrance: Bool { if case .remembrance = store.place { true } else { false } }

    private func tab(_ title: String, _ count: Int, _ place: AppStore.Place, isOn: Bool) -> some View {
        PlainButton(title) { store.go(place) } label: {
            HStack(spacing: 7) {
                Text(title).type(14, isOn ? 650 : 550)
                Text("\(count)").type(14).foregroundStyle(theme.text3)
            }
            .fixedSize().foregroundStyle(isOn ? theme.text : theme.text2).padding(.horizontal, 14).frame(height: 34)
            .background(isOn ? theme.raised : .clear, in: .rect(cornerRadius: 8))
        }
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    @ViewBuilder private func adder(_ life: LifeData) -> some View {
        Group {
            switch store.place {
            case .topic(let id):
                let title = life.topics.first { $0.id == id }?.title ?? ""
                AddField(store: store, name: "New NeuroBit in \(title)") {
                    store.dialog = .neuroBit(editing: nil, topics: [id], title: $0)
                }
            case .neuroBits:
                // With none yet, the button in the middle of the screen is the one to press.
                TextButton(title: "New NeuroBit", size: .page, isPrimary: store.knowledge?.neuroBits.isEmpty == false) {
                    store.dialog = .neuroBit(editing: nil, topics: [], title: "")
                }
            case .people: AddField(store: store, name: "New person") { store.dialog = .person(editing: nil, name: $0) }
            case .remembrance(let year):
                HStack(spacing: 8) {
                    IconButton(name: "Show \(year - 1)", glyph: .left) { store.go(.remembrance(year - 1)) }
                    Text(String(year)).type(16, 650).padding(.horizontal, 4)
                    IconButton(name: "Show \(year + 1)", glyph: .right) { store.go(.remembrance(year + 1)) }
                        .disabled(year >= store.today.year)
                }
            default: AddField(store: store, name: "New Topic") { store.dialog = .topic(editing: nil, title: $0) }
            }
        }
        .disabled(store.isUnreachable && !isRemembrance)
    }

    @ViewBuilder private func screen(_ life: LifeData, _ knowledge: KnowledgeData) -> some View {
        switch store.place {
        case .topic(let id):
            if let topic = life.topics.first(where: { $0.id == id }) {
                TopicPage(store: store, life: life, knowledge: knowledge, topic: topic)
            }
        case .neuroBits: NeuroBitsScreen(store: store, life: life, knowledge: knowledge)
        case .people: PeopleScreen(store: store, life: life, knowledge: knowledge)
        case .remembrance(let year): RemembranceScreen(store: store, life: life, year: year)
        default: TopicsScreen(store: store, life: life, knowledge: knowledge)
        }
    }
}

extension NeuroBit.Kind {
    var glyph: Icon.Glyph {
        switch self {
        case .media: .media
        case .note: .note
        case .document: .document
        }
    }
}

extension SearchResult.FoundAction {
    fileprivate var glyph: Icon.Glyph {
        completedOn != nil ? .check : droppedOn != nil ? .close : waitingSince != nil ? .hourglass : .action
    }
}

// MARK: Search

/// Return opens the first one found, and Escape ends the search.
private struct SearchField: View {
    @Environment(\.theme) private var theme
    @FocusState private var isFocused: Bool
    @Bindable var store: AppStore
    var body: some View {
        HStack(spacing: 9) {
            Icon(glyph: .search).foregroundStyle(theme.text3)
            PlainField(name: "Search", text: $store.search, prompt: "Search").type(13.5).focused($isFocused)
                .onSubmit { Task { await store.openFirstFound() } }
        }
        .padding(.horizontal, 12).frame(minWidth: 120, maxWidth: 240).frame(height: 36)
        .modifier(FieldBox(isFocused: isFocused, isInvalid: false))
        .answers(.search, of: store) { isFocused = true }
        .onChange(of: isFocused) { if isFocused { store.didClickInto(.search) } }
    }
}

/// Where did I write that? `docs/design.md` section 9.13.
private struct SearchResults: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if let failure = store.searchFailure {
                    Text(failure).foregroundStyle(theme.error).padding(.leading, 10)
                } else if let found = store.found {
                    Heading("Found", found.total).padding(.leading, 10).padding(.bottom, 6)
                    if found.hits.isEmpty { note("Nothing has all of these words.") }
                    ForEach(found.hits) { row($0) }
                    if found.hits.count < found.total {
                        note("These are the first \(found.hits.count). Another word finds fewer.").padding(.top, 8)
                    }
                }
            }.padding(EdgeInsets(top: 14, leading: 14, bottom: 20, trailing: 14))
        }.scrollIndicators(.never)
    }

    private func note(_ text: String) -> some View { Text(text).foregroundStyle(theme.text3).padding(.leading, 10) }

    private func row(_ hit: SearchResult.Hit) -> some View {
        let (glyph, title, what): (Icon.Glyph, String, String) =
            switch hit.item {
            case .topic: (.books, hit.title, "Topic")
            case .neuroBit(let id):
                life.neuroBits.first { $0.id == id }.map { ($0.kind.glyph, hit.title, $0.kind.name) } ?? (.books, hit.title, "NeuroBit")
            case .person: (.person, hit.title, "Person")
            case .lifeAspiration(_, let isActive): (.compass, hit.title, isActive ? "Life Aspiration" : "Life Aspiration, inactive")
            case .goal(_, _, let status): (.goal, hit.title, "Goal, \(status.name.lowercased())")
            case .project(_, _, let status): (.project, hit.title, "Project, \(status.name.lowercased())")
            case .action(let action): (action.glyph, hit.title, action.name(today: store.today))
            case .interaction(_, _, let day): (.interaction, hit.title, "Interaction, \(day.short(today: store.today))")
            case .reflection(let day): (.text, "Reflection", day.short(today: store.today))
            case .weeklyReview(let monday): (.text, "Weekly review", "Week of \(monday.short(today: store.today))")
            case .duoCycleReview(_, let start): (.text, "DuoCycle review", "From \(start.short(today: store.today))")
            case .annualReview(let year): (.text, "Annual review", String(year))
            }
        return Hovering { hovering in
            PlainButton("\(title), \(what)") { store.open(hit) } label: {
                HStack(alignment: .top, spacing: 11) {
                    Icon(glyph: glyph, size: 16).foregroundStyle(theme.text3).frame(height: 18)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(title).type(13.5, 600).frame(height: 18)
                        if !hit.excerpt.isEmpty { Text(hit.excerpt).foregroundStyle(theme.text2) }
                    }.lineLimit(1).truncationMode(.tail).frame(maxWidth: .infinity, alignment: .leading)
                    Text(what).type(12.5).foregroundStyle(theme.text2).fixedSize().frame(height: 18)
                }
                .padding(.horizontal, 10).padding(.vertical, 7)
                .background(hovering ? theme.panel : .clear, in: .rect(cornerRadius: 6))
            }
        }
    }
}

// MARK: Topics

/// Is what I know helping a Goal? `docs/design.md` section 9.8.
private struct TopicsScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let knowledge: KnowledgeData
    private static let row: CGFloat = 48, card: CGFloat = 84, dry: CGFloat = 58

    var body: some View {
        let plan = TopicsPlan(life, knowledge)
        if life.topics.isEmpty {
            EmptyScreen(
                title: "No Topics yet", text: "Topics gather what you know, so it comes back when a Goal needs it."
            ) {
                TextButton(title: "New Topic", size: .page, isPrimary: true, name: "Create the first Topic") {
                    store.dialog = .topic(editing: nil, title: "")
                }
            }
        } else {
            ScrollingContent { width in map(plan, width).padding(.top, 6).padding(.bottom, 12) }
        }
        footer
    }

    private struct PlacedRow { let row: TopicsPlan.Row, y: CGFloat }

    private func map(_ plan: TopicsPlan, _ width: CGFloat) -> some View {
        let cards = width - 362, list = cards - 110
        var y: CGFloat = 0, headings: [(TopicsPlan.Section, CGFloat)] = [], rows: [PlacedRow] = []
        for section in plan.sections {
            headings.append((section, y))
            y += 30
            for row in section.rows { rows.append(PlacedRow(row: row, y: y)); y += Self.row }
            y += 10
        }
        let cardTop = { (index: Int) in 30 + CGFloat(index) * (Self.card + 12) }
        let dryTop = cardTop(plan.cards.count)
        let height = max(y, dryTop + CGFloat(plan.withoutTopic.count) * (Self.dry + 12))
        let alignment = life.alignment
        return ZStack(alignment: .topLeading) {
            Canvas { context, _ in
                for placed in rows {
                    for goal in placed.row.goals {
                        guard let index = plan.cards.firstIndex(where: { $0.id == goal.id }) else { continue }
                        context.curve(
                            CGPoint(x: list, y: placed.y + Self.row / 2),
                            CGPoint(x: cards, y: cardTop(index) + Self.card / 2), theme.hue(alignment.hue(of: goal)),
                            width: min(6, 1 + CGFloat(placed.row.neuroBits) * 0.8))
                    }
                }
            }.accessibilityHidden(true)
            ForEach(headings, id: \.0.id) { section, y in
                HStack(spacing: 8) {
                    Text(section.id).type(13.5, 650)
                    Text(section.hint).foregroundStyle(theme.text3)
                }.padding(.leading, 10).padding(.bottom, 4).at(0, y, nil, 30, .bottomLeading)
            }
            ForEach(rows, id: \.row.id) { topicRow($0.row).at(0, $0.y, list, Self.row) }
            ForEach(Array(plan.cards.enumerated()), id: \.element.id) { index, card in
                PlainButton("\(card.goal.title), \(card.status)") { store.open(card.goal) } label: {
                    GoalCardBox(
                        small: alignment.aspiration(of: card.goal)?.title ?? "", title: card.goal.title,
                        status: card.status, hue: alignment.hue(of: card.goal)
                    ) {}.frame(width: 362, height: Self.card)
                }.offset(x: cards, y: cardTop(index))
            }
            ForEach(Array(plan.withoutTopic.enumerated()), id: \.element.id) { index, goal in
                GoalCardBox(small: "", title: goal.title, status: "No Topic yet", hue: nil, isDry: true) {
                    TopicsButton(store: store, title: "Choose Topics", goal: goal)
                }
                .frame(width: 362, height: Self.dry).offset(x: cards, y: dryTop + CGFloat(index) * (Self.dry + 12))
            }
        }
        .frame(width: width, height: height, alignment: .topLeading)
    }

    private func topicRow(_ row: TopicsPlan.Row) -> some View {
        let hues = Set(row.goals.map(life.alignment.hue(of:)))
        return Hovering { hovering in
            PlainButton("Topic \(row.topic.title)\(row.goals.isEmpty ? "" : ", feeds \(row.goals.map(\.title).joined(separator: ", "))")") {
                store.go(.topic(row.id))
            } label: {
                HStack(spacing: 16) {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(row.topic.title).type(15, 650).frame(height: 18)
                        if !row.topic.details.isEmpty {
                            Text(row.topic.details).foregroundStyle(theme.text2).frame(height: 18)
                        }
                    }.lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                    HStack(spacing: 0) {
                        count(.books, row.neuroBits, "NeuroBits")
                        count(.person, row.people, "People")
                        count(.interaction, row.interactions, "Interactions")
                        count(.action, row.openActions, "Open Actions")
                    }
                    Circle().fill(theme.hue(hues.count == 1 ? hues.first! : nil)).frame(width: 10, height: 10)
                }
                .padding(.leading, 10).frame(height: Self.row)
                .background(hovering ? theme.panel : .clear, in: .rect(cornerRadius: 8))
            }
        }
    }

    /// Blank when there is none.
    private func count(_ glyph: Icon.Glyph, _ n: Int, _ what: String) -> some View {
        HStack(spacing: 6) {
            if n > 0 {
                Icon(glyph: glyph, size: 15).foregroundStyle(theme.text3)
                Text("\(n)").type(13.5, 550).foregroundStyle(theme.text2)
            }
        }
        .fixedSize().frame(width: 42, alignment: .leading).help(n > 0 ? what : "")
    }

    private var footer: some View {
        let viewing = knowledge.neuroBits.filter { $0.stage == .viewing }
        let planned = knowledge.neuroBits.count { $0.stage == .plan }
        return HStack(spacing: 20) {
            Text("Viewing now").type(13.5, 650).fixedSize()
            if viewing.isEmpty { Text("Nothing in progress.").foregroundStyle(theme.text3) }
            ForEach(viewing.prefix(3)) { bit in
                PlainButton("Open \(bit.title)") {
                    store.open(bit.id)
                } label: {
                    HStack(spacing: 9) {
                        Icon(glyph: .media, size: 16).foregroundStyle(theme.text2)
                        Text(bit.title).type(13.5, 650)
                        Text(titles(of: bit.topics, in: life)).foregroundStyle(theme.text2)
                    }
                    .lineLimit(1).padding(.horizontal, 13).frame(height: 36)
                    .background(theme.raised, in: .rect(cornerRadius: 8))
                }
            }
            Spacer(minLength: 0)
            if planned > 0 {
                PlainButton { store.go(.neuroBits) } label: {
                    Text("\(planned) more planned").foregroundStyle(theme.text3).fixedSize()
                }
            }
        }
        .modifier(FooterBar(height: 58))
    }
}

/// "Running, Sleep"
private func titles(of topics: [RecordID<Topic>], in life: LifeData) -> String {
    life.topics.filter { topics.contains($0.id) }.map(\.title).joined(separator: ", ")
}

/// Opens the picker for a Goal's Topics.
private struct TopicsButton: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let title: String
    let goal: Goal
    var body: some View {
        MenuButton(name: "\(title) for \(goal.title)") { store.show(.goalTopics(goal.id), under: $0) } label: {
            Text(title).type(12.5, 600).fixedSize().padding(.horizontal, 10).frame(height: 24)
                .background(theme.raised, in: .rect(cornerRadius: 6))
        }.disabled(store.isUnreachable)
    }
}

// MARK: One Topic

/// Knowledge comes in on the left, and progress goes out on the right.
/// `docs/design.md` section 9.9.
private struct TopicPage: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let knowledge: KnowledgeData
    let topic: Topic
    private static let row: CGFloat = 32
    /// Rows that a section shows before "4 more".
    private static let limit = 8

    private enum Line {
        case bit(NeuroBit), person(Person), talk(Interaction, with: Person), goal(Goal), open(Action), done(Action), more(String, Int)
        var height: CGFloat { if case .goal = self { 86 } else { TopicPage.row } }
    }
    private struct Section { let title: String, count: Int, lines: [Line], gap: CGFloat }
    private struct Placed { let heading: (title: String, count: Int)?, line: Line?, y: CGFloat }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                IconButton(name: "Back to Topics", glyph: .left) { store.go(.topics) }
                Text(topic.title).type(24, 650).padding(.leading, 6)
                Text(topic.details).type(15).foregroundStyle(theme.text2).lineLimit(1).padding(.leading, 14)
                Spacer()
                TextButton(title: "Edit", name: "Edit Topic") { store.dialog = .topic(editing: topic, title: topic.title) }
                    .disabled(store.isUnreachable)
            }.padding(.horizontal, 24).frame(height: 54)
            Local(Set<String>()) { $expanded in
                ScrollingContent { width in map(width, $expanded) }
            }
        }
    }

    private func limited(_ title: String, _ lines: [Line], _ expanded: Set<String>) -> [Line] {
        guard lines.count > Self.limit, !expanded.contains(title) else { return lines }
        return Array(lines.prefix(Self.limit)) + [.more(title, lines.count - Self.limit)]
    }

    private func place(_ sections: [Section]) -> (lines: [Placed], height: CGFloat) {
        var y: CGFloat = 24, placed: [Placed] = []
        for section in sections where section.count > 0 {
            placed.append(Placed(heading: (section.title, section.count), line: nil, y: y))
            y += 28
            for line in section.lines { placed.append(Placed(heading: nil, line: line, y: y)); y += line.height }
            y += section.gap
        }
        return (placed, y)
    }

    private func map(_ width: CGFloat, _ expanded: Binding<Set<String>>) -> some View {
        let right = width - 362, hub = right - 234, left = hub - 86
        let shown = expanded.wrappedValue
        let bits = knowledge.neuroBits.filter { $0.topics.contains(topic.id) }
        func section(_ title: String, _ lines: [Line], gap: CGFloat = 8) -> Section {
            Section(title: title, count: lines.count, lines: limited(title, lines, shown), gap: gap)
        }
        let known = place([
            section("Media", [NeuroBit.Stage.viewing, .plan, .completed].flatMap { stage in bits.filter { $0.stage == stage } }.map(Line.bit)),
            section("Notes", bits.filter { $0.kind == .note }.map(Line.bit)),
            section("Documents", bits.filter { $0.kind == .document }.map(Line.bit)),
            section("People", knowledge.people.filter { $0.topics.contains(topic.id) }.map(Line.person)),
            section(
                "Interactions",
                knowledge.interactions(about: topic.id).compactMap { talk in
                    knowledge.people.first { $0.id == talk.person }.map { .talk(talk, with: $0) }
                }),
        ])
        let goals = life.alignment.goals.filter { $0.topics.contains(topic.id) && $0.isAhead }
        let (open, recent) = life.openAndDoneLately { $0.topics.contains(topic.id) }
        let served = place([
            section(goals.count == 1 ? "Goal" : "Goals", goals.map(Line.goal), gap: 0),
            section("Open Actions", open.map(Line.open), gap: 10),
            section("Done in the last 30 days", recent.map(Line.done)),
        ])
        let isUnused = goals.isEmpty && open.isEmpty
        let height = max(known.height, served.height, 244) + 10
        let shorter = served.height > 24 && known.height > 24 ? min(known.height, served.height) : max(known.height, served.height)
        let middle = max(114, shorter / 2 + 12)
        return ZStack(alignment: .topLeading) {
            Canvas { context, _ in
                for placed in known.lines where placed.line != nil {
                    context.curve(
                        CGPoint(x: left, y: placed.y + Self.row / 2), CGPoint(x: hub, y: middle),
                        theme.hue(nil).opacity(0.7), width: 1.5)
                }
                for placed in served.lines {
                    switch placed.line {
                    case .goal(let goal):
                        context.curve(
                            CGPoint(x: hub + 148, y: middle), CGPoint(x: right, y: placed.y + 37),
                            theme.hue(life.alignment.hue(of: goal)), width: 3)
                    case .open(let action):
                        context.curve(
                            CGPoint(x: hub + 148, y: middle), CGPoint(x: right, y: placed.y + Self.row / 2),
                            theme.hue(life.alignment.hue(of: life.alignment.goal(servedBy: action))), width: 1.75)
                    default: break
                    }
                }
            }.accessibilityHidden(true)
            Text("What you know").foregroundStyle(theme.text2).at(0, 0, nil, 24)
            Text("What it serves").foregroundStyle(theme.text2).at(right, 0, nil, 24)
            column(known.lines, 0, left, expanded)
            hubBox(goals).at(hub, middle - 34, 148, 68)
            column(served.lines, right, 362, expanded)
            if isUnused {
                GoalCardBox(small: "", title: "Nothing uses this yet", status: "No Goal or open Action", hue: nil, isDry: true) {
                    linkButton
                }.at(right, served.lines.isEmpty ? middle - 30 : served.height + 10, 362, 60)
            }
        }
        .frame(width: width, height: height + (isUnused && !served.lines.isEmpty ? 80 : 0), alignment: .topLeading)
    }

    private func hubBox(_ goals: [Goal]) -> some View {
        let hues = Set(goals.map(life.alignment.hue(of:)))
        let hue = hues.count == 1 ? hues.first! : nil
        return Text(topic.title).type(17, 650).lineLimit(2).multilineTextAlignment(.center).padding(.horizontal, 10)
            .frame(width: 148, height: 68)
            .background {
                RoundedRectangle(cornerRadius: 9).fill(hue.map(theme.card) ?? theme.raised)
                    .strokeBorder(theme.hue(hue), lineWidth: 2)
            }
    }

    private var linkButton: some View {
        MenuButton(name: "Link a Goal to \(topic.title)") { frame in
            store.show(
                .choices(
                    life.alignment.activeGoals.map { goal in
                        Choice(title: goal.title) {
                            Task {
                                await store.change(goal.id.uuid) { (repository, _) async throws(ServerRefusal) in
                                    try await repository.setTopics(goal.topics + [topic.id], of: goal.id)
                                }
                            }
                        }
                    }), under: frame)
        } label: {
            Text("Link a Goal").type(12.5, 600).fixedSize().padding(.horizontal, 10).frame(height: 24)
                .background(theme.raised, in: .rect(cornerRadius: 6))
        }.disabled(store.isUnreachable || life.alignment.activeGoals.isEmpty)
    }

    private func column(_ lines: [Placed], _ x: CGFloat, _ width: CGFloat, _ expanded: Binding<Set<String>>) -> some View {
        ForEach(lines.indices, id: \.self) { index in
            let placed = lines[index]
            Group {
                if let heading = placed.heading {
                    HStack(spacing: 8) {
                        Text(heading.title).type(13.5, 650)
                        Text("\(heading.count)").foregroundStyle(theme.text3)
                    }.padding(.leading, 10).padding(.bottom, 4).frame(width: width, height: 28, alignment: .bottomLeading)
                } else if let line = placed.line {
                    content(line, expanded).frame(width: width, alignment: .leading)
                }
            }.offset(x: x, y: placed.y)
        }
    }

    @ViewBuilder private func content(_ line: Line, _ expanded: Binding<Set<String>>) -> some View {
        switch line {
        case .bit(let bit):
            ListRow(glyph: bit.kind.glyph, title: bit.title) {
                if let rating = bit.rating { Stars(rating: rating) } else {
                    Text(bit.stage?.name ?? bit.site).type(12.5).foregroundStyle(theme.text2)
                }
            } open: {
                store.open(bit.id)
            }
        case .person(let person):
            let last = knowledge.interactions(with: person.id).first
            ListRow(glyph: .person, title: person.name) {
                Text(last.map { "Last spoke \($0.on.short(today: life.today))" } ?? "No interactions yet").type(12.5)
                    .foregroundStyle(theme.text2)
            } open: {
                store.open(person.id)
            }
        case .talk(let talk, let person):
            ListRow(glyph: .interaction, title: talk.firstLine.isEmpty ? "No note" : talk.firstLine) {
                Text("\(person.name), \(talk.on.short(today: life.today))").type(12.5).foregroundStyle(theme.text2)
            } open: {
                store.open(person.id)
            }
        case .goal(let goal):
            PlainButton("\(goal.title), \(goal.status.name)") { store.open(goal) } label: {
                GoalCardBox(
                    small: life.alignment.aspiration(of: goal)?.title ?? "", title: goal.title,
                    status: "\(goal.status.name), target \(goal.target.short(today: life.today))",
                    hue: life.alignment.hue(of: goal)
                ) {}.frame(height: 74)
            }
        case .open(let action), .done(let action):
            ActionLine(store: store, action: action).padding(.horizontal, 10)
        case .more(let title, let count):
            PlainButton("\(count) more \(title)") { expanded.wrappedValue.insert(title) } label: {
                Text("\(count) more").foregroundStyle(theme.text2).padding(.leading, 38).frame(height: Self.row)
            }
        }
    }
}

/// A 32 high row: an icon, a title, and something at the right.
private struct ListRow<Trailing: View>: View {
    @Environment(\.theme) private var theme
    let glyph: Icon.Glyph
    let title: String
    var isSelected = false
    @ViewBuilder let trailing: Trailing
    let open: () -> Void
    var body: some View {
        Hovering { hovering in
            PlainButton(title, action: open) {
                HStack(spacing: 11) {
                    Icon(glyph: glyph, size: 16).foregroundStyle(theme.text3)
                    Text(title).type(13.5, 500).lineLimit(1).truncationMode(.tail)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    trailing.fixedSize()
                }
                .padding(.horizontal, 10).frame(height: 32)
                .background(isSelected ? theme.raised : hovering ? theme.panel : .clear, in: .rect(cornerRadius: 6))
            }
            .accessibilityAddTraits(isSelected ? .isSelected : [])
        }
    }
}

/// An Action under what it is about, 32 high.
struct ActionLine: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let action: Action
    /// What a click on its title does, if anything.
    var open: (() -> Void)?
    var body: some View {
        HStack(spacing: 11) {
            if action.isDone {
                Icon(glyph: .check, size: 16).foregroundStyle(theme.done)
            } else {
                Checkbox(
                    name: "Complete \(action.title.text)", isOn: false, isSaving: store.saving.contains(action.id.uuid)
                ) { Task { await store.toggleDone(action) } }.disabled(store.isUnreachable)
            }
            if let open { PlainButton("Show \(action.title.text)", action: open) { title }.help(action.title.text) } else { title }
            let day = action.completedOn ?? action.doDate
            Text(action.isWaiting ? "Waiting" : day == store.today && !action.isDone ? "Today" : day.short(today: store.today)).type(12.5)
                .foregroundStyle(action.isOverdue(on: store.today) ? theme.attention : theme.text2)
        }.frame(height: 32)
    }
    private var title: some View {
        Text(action.title.text).type(13.5, action.isDone ? 400 : 500)
            .foregroundStyle(action.isDone ? theme.text2 : theme.text).lineLimit(1).truncationMode(.tail)
            .frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
    }
}

// MARK: Side panels

private struct FactRow<Content: View>: View {
    @Environment(\.theme) private var theme
    let label: String
    @ViewBuilder let content: Content
    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text(label).foregroundStyle(theme.text2)
            Spacer(minLength: 0)
            content
        }.frame(minHeight: 28)
    }
}

private struct NotableRow: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let item: Notable.Item
    let title: String
    var body: some View {
        FactRow(label: "Notable") {
            let mark = store.life?.notable(item)
            PlainButton(mark == nil ? "Mark \(title) notable" : "Notable \(title)") {
                store.dialog = nil
                if let mark {
                    Task { await store.unmark(mark) }
                } else {
                    store.dialog = .notable(item, title: title, existing: nil)
                }
            } label: {
                HStack(spacing: 4) {
                    Icon(glyph: .spark, filled: mark != nil).foregroundStyle(mark == nil ? theme.text2 : theme.notable)
                    Text(mark == nil ? "Mark notable" : "Notable").foregroundStyle(mark == nil ? theme.text2 : theme.text)
                }
            }
            .help(mark == nil ? "" : "Click to unmark").disabled(store.isUnreachable)
        }
    }
}

// MARK: NeuroBits

/// What am I taking in, and what have I kept? `docs/design.md` section 9.10.
private struct NeuroBitsScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let knowledge: KnowledgeData

    private var filter: NeuroBit.Filter { store.bitFilter }
    private var selected: NeuroBit? { knowledge.neuroBits.first { $0.id == store.selectedBit } }

    var body: some View {
        if knowledge.neuroBits.isEmpty {
            EmptyScreen(title: "No NeuroBits yet", text: "A NeuroBit is something you watch, read, or write down.") {
                TextButton(title: "New NeuroBit", size: .page, isPrimary: true, name: "Add the first NeuroBit") {
                    store.dialog = .neuroBit(editing: nil, topics: [], title: "")
                }.disabled(store.isUnreachable)
            }
        } else {
            columns
        }
    }

    private var columns: some View {
        TwoColumns(hasRule: false) {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    SegmentedControl(
                        segments: NeuroBit.Filter.allCases.map { ($0, $0.rawValue) }, chosen: filter, size: .filter, name: "Show"
                    ) { store.filterNeuroBits($0) }.padding(.bottom, 14)
                    if filter == .all || filter == .media { pipeline.padding(.bottom, 18) }
                    switch filter {
                    case .all:
                        HStack(alignment: .top, spacing: 24) { rows(.notes); rows(.documents) }
                    case .media: EmptyView()
                    case .notes, .documents: cards(filter)
                    }
                }.padding(EdgeInsets(top: 14, leading: 24, bottom: 20, trailing: 24))
            }.scrollIndicators(.never)
        } side: {
            if let selected { side(selected) } else {
                Text("No \(filter.rawValue) yet.").foregroundStyle(theme.text3)
            }
        }
    }

    private var pipeline: some View {
        VStack(alignment: .leading, spacing: 8) {
            Heading("Media", knowledge.neuroBits.count { $0.stage != nil })
            HStack(alignment: .top, spacing: 14) {
                ForEach(NeuroBit.Stage.allCases, id: \.self) { stage in
                    let bits = knowledge.neuroBits.filter { $0.stage == stage }
                    LazyVStack(alignment: .leading, spacing: 0) {
                        HStack(spacing: 7) {
                            Text(stage.name).type(13.5, 600).foregroundStyle(stage == .viewing ? theme.text : theme.text2)
                            Text("\(bits.count)").foregroundStyle(theme.text3)
                        }.frame(height: 18).padding(.bottom, 9)
                        (stage == .plan ? theme.line : stage == .viewing ? theme.text : theme.done).frame(height: 3)
                            .padding(.bottom, 8)
                        ForEach(bits) { card($0, isLong: false) }
                        if bits.isEmpty {
                            Text(
                                stage == .plan ? "Nothing planned"
                                    : stage == .viewing ? "Nothing in progress" : "Nothing finished yet"
                            ).foregroundStyle(theme.text3)
                        }
                    }.frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
    }

    private func rows(_ filter: NeuroBit.Filter) -> some View {
        let bits = knowledge.neuroBits(in: filter)
        return LazyVStack(alignment: .leading, spacing: 0) {
            Heading(filter.rawValue, bits.count).padding(.bottom, 6)
            ForEach(bits) { bit in
                ListRow(glyph: bit.kind.glyph, title: bit.title, isSelected: bit.id == selected?.id) {
                    Text(life.topics.first { bit.topics.contains($0.id) }?.title ?? "").type(12.5)
                        .foregroundStyle(theme.text2)
                } open: { store.choose(bit.id) }
                .padding(.leading, -10)
            }
        }.frame(maxWidth: .infinity, alignment: .leading)
    }

    private func cards(_ filter: NeuroBit.Filter) -> some View {
        let bits = knowledge.neuroBits(in: filter)
        return LazyVStack(alignment: .leading, spacing: 0) {
            Heading(filter.rawValue, bits.count).padding(.bottom, 6)
            ForEach(bits) { card($0, isLong: true) }
        }
    }

    private func card(_ bit: NeuroBit, isLong: Bool) -> some View {
        let isSelected = bit.id == selected?.id
        return Hovering { hovering in
            PlainButton(bit.title) { store.choose(bit.id) } label: {
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        Text(bit.title).type(isLong ? 15 : 13.5, 600).lineLimit(1).truncationMode(.tail)
                        if life.notable(.neuroBit(bit.id)) != nil {
                            Icon(glyph: .spark, filled: true).foregroundStyle(theme.notable)
                        }
                    }.frame(height: 18)
                    if isLong, !bit.body.isEmpty {
                        Text(bit.body).foregroundStyle(theme.text2).multilineTextAlignment(.leading).lineLimit(4)
                    }
                    HStack(spacing: 7) {
                        if let rating = bit.rating { Stars(rating: rating) }
                        Text(titles(of: bit.topics, in: life)).type(12.5).foregroundStyle(theme.text2).lineLimit(1)
                        if isLong {
                            Spacer()
                            Text(bit.site).type(12.5).foregroundStyle(theme.text3)
                        }
                    }.frame(height: 18)
                }
                .padding(.horizontal, isLong ? 15 : 12).padding(.vertical, isLong ? 13 : 10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background {
                    RoundedRectangle(cornerRadius: 8).fill(isSelected || hovering ? theme.raised : theme.panel)
                        .strokeBorder(isSelected ? theme.text : .clear, lineWidth: 1.5)
                }
            }
            .accessibilityAddTraits(isSelected ? .isSelected : [])
        }
        .padding(.bottom, 7)
    }

    private func side(_ bit: NeuroBit) -> some View {
        let topics = Set(bit.topics)
        let goals = life.alignment.activeGoals.filter { !topics.isDisjoint(with: $0.topics) }
        return VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 7) {
                Icon(glyph: bit.kind.glyph)
                Text([bit.kind.name, bit.stage?.name].compactMap { $0 }.joined(separator: ", ")).type(13)
                Spacer()
                TextButton(title: "Edit", name: "Edit NeuroBit") {
                    store.dialog = .neuroBit(editing: bit, topics: bit.topics, title: bit.title)
                }.disabled(store.isUnreachable)
            }.foregroundStyle(theme.text2)
            Text(bit.title).type(22, 650).fixedSize(horizontal: false, vertical: true)
            if !bit.changes.isEmpty {
                HStack(spacing: 6) {
                    ForEach(Array(bit.changes.enumerated()), id: \.offset) { index, change in
                        TextButton(title: change.verb, size: .page, isPrimary: index == 0, name: "\(change.verb) \(bit.title)") {
                            Task { await store.changeNeuroBit(bit.id) { $0.move(to: change.status) } }
                        }
                    }
                }.disabled(store.isUnreachable || store.saving.contains(bit.id.uuid))
            }
            if bit.stage == .completed {
                FactRow(label: "Rating") {
                    HStack(spacing: 4) {
                        ForEach(1...5, id: \.self) { n in
                            let isOn = (bit.rating ?? 0) >= n
                            PlainButton("Rate \(n) of 5") {
                                Task { await store.changeNeuroBit(bit.id) { $0.rate(n) } }
                            } label: {
                                Icon(glyph: .star, size: 18, filled: isOn).foregroundStyle(isOn ? theme.star : theme.text3)
                            }
                        }
                    }.disabled(store.isUnreachable)
                }
            }
            if !bit.body.isEmpty {
                Text(bit.body).type(14.5).lineSpacing(4).fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
            } else if bit.stage == nil {
                Text("No text yet.").type(14.5).foregroundStyle(theme.text3)
            }
            if let url = URL(string: bit.url), !bit.site.isEmpty {
                FactRow(label: "Link") {
                    Link(destination: url) {
                        HStack(spacing: 4) {
                            Icon(glyph: .link)
                            Text(bit.site).underline().lineLimit(1)
                        }.foregroundStyle(theme.text)
                    }.buttonStyle(.plain)
                }
            }
            FactRow(label: "Topics") { TopicTags(store: store, topics: bit.topics) }
            NotableRow(store: store, item: .neuroBit(bit.id), title: bit.title)
            if let failure = store.failure, failure.subject == bit.id.uuid { ErrorLine(failure.message) }
            HStack {
                Text("Used in").type(14, 650)
                Spacer()
                TextButton(title: "Add an Action", name: "Add an Action for \(bit.title)") { store.planAction(using: bit) }
                    .disabled(store.isUnreachable)
            }.padding(.top, 12)
            let uses = life.openAndDoneLately { $0.neuroBit == bit.id }
            if uses.open.isEmpty && uses.done.isEmpty { Text("No Action lately.").foregroundStyle(theme.text3) }
            VStack(spacing: 0) { ForEach(uses.open + uses.done) { ActionLine(store: store, action: $0) } }
            Text("Feeds").type(14, 650).padding(.top, 12)
            if goals.isEmpty { Text("No Goal uses its Topics yet.").foregroundStyle(theme.attention) }
            ForEach(goals) { goal in
                PlainButton("Feeds \(goal.title)") { store.open(goal) } label: {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(life.alignment.aspiration(of: goal)?.title ?? "").type(12).foregroundStyle(theme.text2)
                        Text(goal.title).type(13.5, 650)
                    }
                    .lineLimit(1).padding(.vertical, 4).padding(.leading, 16)
                    .overlay(alignment: .leading) { theme.hue(life.alignment.hue(of: goal)).frame(width: 4) }
                }
            }
        }
    }
}

// MARK: People

/// Who have I not spoken to? `docs/design.md` section 9.11.
private struct PeopleScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let knowledge: KnowledgeData
    /// Days that the chart covers.
    private static let days = 84
    private static let left: CGFloat = 222, row: CGFloat = 66

    private var selected: Person? { knowledge.people.first { $0.id == store.selectedPerson } }

    var body: some View {
        if knowledge.people.isEmpty {
            EmptyScreen(title: "No people yet", text: "Keep who matters here, and when you last spoke.") {
                TextButton(title: "New person", size: .page, isPrimary: true, name: "Add the first person") {
                    store.dialog = .person(editing: nil, name: "")
                }
            }
        } else {
            TwoColumns(hasRule: false) { GeometryReader { space in chart(space.size.width - 24) }.padding(.leading, 24) } side: {
                if let selected { side(selected).id(selected.id) }
            }
        }
    }

    private func chart(_ width: CGFloat) -> some View {
        let today = width - 20, first = life.today.adding(-Self.days)
        let x = { (day: Day) in
            Self.left + CGFloat(max(0, first.days(until: day))) / CGFloat(Self.days) * (today - Self.left)
        }
        var months: [Day] = [], month = first.firstOfNextMonth
        while month <= life.today { months.append(month); month = month.firstOfNextMonth }
        let people = knowledge.quietestFirst, height = CGFloat(people.count) * Self.row
        return VStack(spacing: 0) {
            ZStack(alignment: .topLeading) {
                Text("Longest quiet first").at(0, 14)
                Text(first.short(today: life.today)).at(Self.left, 14)
                ForEach(months, id: \.self) { month in
                    // Leaves room for "5 Nov" and "Today".
                    if x(month) - Self.left > 60, today - x(month) > 60 { Text(month.monthName.prefix(3)).at(x(month), 14) }
                }
                Text("Today").type(12.5, 650).foregroundStyle(theme.text).at(today - 34, 14)
            }
            .type(12.5).foregroundStyle(theme.text3).frame(width: width, height: 40, alignment: .topLeading)
            ScrollView {
                ZStack(alignment: .topLeading) {
                    VStack(spacing: 0) { ForEach(people) { personRow($0) } }
                    Canvas { context, _ in
                        for day in [first] + months { context.grid(x: x(day), height: height, theme.line) }
                        context.today(x: today, height: height, theme.text)
                        for (index, person) in people.enumerated() {
                            draw(
                                knowledge.interactions(with: person.id).map(\.on), y: (CGFloat(index) + 0.5) * Self.row, x,
                                first: first, today: today, in: context)
                        }
                    }.allowsHitTesting(false).accessibilityHidden(true)
                    ForEach(Array(people.enumerated()), id: \.element.id) { index, person in
                        gap(person, first, x, today).frame(height: 20).offset(y: (CGFloat(index) + 0.5) * Self.row - 10)
                    }.allowsHitTesting(false)
                }
                .frame(width: width, height: height, alignment: .topLeading)
            }.scrollIndicators(.never)
        }
    }

    private func draw(
        _ days: [Day], y: CGFloat, _ x: (Day) -> CGFloat, first: Day, today: CGFloat, in context: GraphicsContext
    ) {
        func dotted(from start: CGFloat) {
            var path = Path()
            path.move(to: CGPoint(x: start, y: y))
            path.addLine(to: CGPoint(x: today, y: y))
            context.stroke(path, with: .color(theme.text3), style: StrokeStyle(lineWidth: 2, dash: [3, 6]))
        }
        let shown = days.filter { $0 >= first }
        guard let last = shown.first, let oldest = shown.last else { return dotted(from: Self.left) }
        dotted(from: x(last))
        // Older conversations carry the line in from the left.
        context.line(days.count > shown.count ? Self.left : x(oldest), x(last), y: y, theme.text2)
        for day in shown {
            context.fill(Path(ellipseIn: CGRect(x: x(day) - 6, y: y - 6, width: 12, height: 12)), with: .color(theme.text))
        }
    }

    /// How long it has been, on the dotted part.
    @ViewBuilder private func gap(_ person: Person, _ first: Day, _ x: (Day) -> CGFloat, _ today: CGFloat) -> some View {
        let last = knowledge.interactions(with: person.id).first?.on
        let isSelected = person.id == selected?.id
        let days = last.map { $0.days(until: life.today) }
        if last == nil || days! > 20 {
            let text = days.map(KnowledgeData.ago) ?? "No interactions yet"
            let start = last.map { $0 < first ? Self.left : x($0) }
            Text(text).type(12.5).foregroundStyle(theme.text2).padding(.horizontal, 10).fixedSize()
                .background(isSelected ? theme.raised : theme.bg)
                .offset(x: start.map { ($0 + today) / 2 - Fonts.width(text, 12.5) / 2 - 10 } ?? Self.left + 6)
        }
    }

    private func personRow(_ person: Person) -> some View {
        let isSelected = person.id == selected?.id
        return PlainButton("Person \(person.name)") { store.selectedPerson = person.id } label: {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 6) {
                    Text(person.name).type(14.5, 650).lineLimit(1)
                    if life.notable(.person(person.id)) != nil {
                        Icon(glyph: .spark, filled: true).foregroundStyle(theme.notable)
                    }
                }.frame(height: 18)
                Text(person.note).type(12.5).foregroundStyle(theme.text2).lineLimit(2).multilineTextAlignment(.leading)
            }
            .frame(width: 196, alignment: .leading).padding(.leading, 10)
            .frame(maxWidth: .infinity, alignment: .leading).frame(height: Self.row)
            .background(isSelected ? theme.raised : .clear).overlay(alignment: .top) { theme.line.frame(height: 1) }
        }
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }

    private func side(_ person: Person) -> some View {
        let interactions = knowledge.interactions(with: person.id)
        return VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 7) {
                Icon(glyph: .person)
                Text("Person").type(13)
                Spacer()
                TextButton(title: "Edit", name: "Edit person") { store.dialog = .person(editing: person, name: person.name) }
                    .disabled(store.isUnreachable)
            }.foregroundStyle(theme.text2)
            Text(person.name).type(22, 650)
            if !person.note.isEmpty { Text(person.note).type(14.5).lineSpacing(4).fixedSize(horizontal: false, vertical: true) }
            FactRow(label: "Topics") { TopicTags(store: store, topics: person.topics) }
            NotableRow(store: store, item: .person(person.id), title: person.name)
            HStack {
                Text("Actions").type(14, 650)
                Spacer()
                TextButton(title: "Add an Action", name: "Add an Action about \(person.name)") { store.planAction(about: person.id) }
                    .disabled(store.isUnreachable)
            }.padding(.top, 12)
            let about = life.openAndDoneLately { $0.person == person.id }
            if about.open.isEmpty && about.done.isEmpty { Text("No Action lately.").foregroundStyle(theme.text3) }
            VStack(spacing: 0) { ForEach(about.open + about.done) { ActionLine(store: store, action: $0) } }
            Heading("Interactions", interactions.count).padding(.top, 12)
            NewInteraction(store: store, person: person)
            if let failure = store.failure, !store.isRefused(.newTopic) { ErrorLine(failure.message) }
            if interactions.isEmpty { Text("No interactions yet. Add the first above.").foregroundStyle(theme.text3) }
            VStack(spacing: 0) {
                ForEach(Array(interactions.enumerated()), id: \.element.id) { index, interaction in
                    InteractionRow(store: store, interaction: interaction, isFirst: index == 0)
                }
            }
        }
    }
}

/// What is typed into New interaction and not added yet.
struct InteractionDraft: Equatable {
    /// `nil` is today.
    var date: String?
    var note = "", topics: [RecordID<Topic>] = []
    static func name(for person: Person) -> String { "Interaction with \(person.name)" }
}

private struct NewInteraction: View {
    @Environment(\.theme) private var theme
    @FocusState private var isWriting: Bool
    let store: AppStore
    let person: Person
    var body: some View {
        Kept(
            store: store, name: InteractionDraft.name(for: person), id: person.id.text, initial: InteractionDraft(),
            isTyped: { !$0.note.isEmpty }
        ) { $draft, finish in
            let day = draft.date.map { Day(iso: $0) } ?? store.today
            let isBad = day == nil && (draft.date?.count ?? 0) >= 10 || (day ?? store.today) > store.today
            let add = {
                guard let day, !isBad else { return }
                let interaction = Interaction(
                    person: person.id, on: day, note: draft.note.trimmingCharacters(in: .whitespacesAndNewlines),
                    topics: draft.topics)
                Task {
                    let refusal = await store.change { (repository, _) async throws(ServerRefusal) in
                        try await repository.add(interaction)
                    }
                    finish(refusal)
                }
            }
            HStack(alignment: .firstTextBaseline, spacing: 11) {
                if draft.date != nil {
                    PlainField(
                        name: "Interaction date", text: Binding(get: { draft.date ?? "" }, set: { draft.date = $0 }),
                        prompt: "YYYY-MM-DD", color: isBad ? theme.error : nil
                    )
                    .frame(width: 82).onSubmit(add)
                } else {
                    PlainButton("Change the date") { draft.date = store.today.iso } label: {
                        Text("Today").foregroundStyle(theme.text2)
                    }
                }
                PlainField(name: "What you talked about", text: $draft.note, prompt: "What you talked about", axis: .vertical)
                    .focused($isWriting).onSubmit(add)
                    .answers(.newInteraction(person.id), of: store) { isWriting = true }
            }
            .type(13.5).padding(.horizontal, 12).padding(.vertical, 9).frame(minHeight: 36)
            .background(theme.raised, in: .rect(cornerRadius: 8)).disabled(store.isUnreachable)
            if isBad { ErrorLine("Write a date up to today as YYYY-MM-DD.") }
            // Out of the way until there is something to give a Topic.
            if !draft.note.isEmpty || !draft.topics.isEmpty {
                TopicPicker(store: store, name: "interaction", chosen: draft.topics) { draft.topics = draft.topics.toggling($0) }
                HStack {
                    Spacer()
                    TextButton(title: "Add", name: "Add interaction", action: add).disabled(isBad || store.isUnreachable)
                }
            }
        }
    }
}

private struct InteractionRow: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let interaction: Interaction
    let isFirst: Bool
    private struct Draft: Equatable { var date: String, note: String, topics: [RecordID<Topic>] }
    var body: some View {
        let stored = Draft(date: interaction.on.iso, note: interaction.note, topics: interaction.topics)
        Kept(
            store: store, name: "Interaction \(interaction.on.short(today: store.today))", id: interaction.id.text,
            initial: Draft?.none, isTyped: { $0 != nil && $0 != stored }
        ) { $draft, finish in
            Group {
                if draft != nil {
                    VStack(alignment: .leading, spacing: 8) {
                        let day = Day(iso: draft?.date ?? "").flatMap { $0 <= store.today ? $0 : nil }
                        let save = {
                            guard let day, let draft else { return }
                            let edited = Interaction(
                                id: interaction.id, person: interaction.person, on: day,
                                note: draft.note.trimmingCharacters(in: .whitespacesAndNewlines), topics: draft.topics)
                            Task {
                                let refusal = await store.change { (repository, _) async throws(ServerRefusal) in
                                    try await repository.edit(edited)
                                }
                                finish(refusal)
                            }
                        }
                        Field(
                            name: "Edited date", text: Binding(get: { draft?.date ?? "" }, set: { draft?.date = $0 }),
                            prompt: "YYYY-MM-DD", isInvalid: day == nil, submit: save
                        ).frame(width: 130)
                        Field(
                            name: "Edited note", text: Binding(get: { draft?.note ?? "" }, set: { draft?.note = $0 }),
                            startsFocused: true, grows: true, submit: save)
                        TopicPicker(store: store, name: interaction.id.text, chosen: draft?.topics ?? []) { topic in
                            draft?.topics = (draft?.topics ?? []).toggling(topic)
                        }
                        HStack(spacing: 6) {
                            Spacer()
                            TextButton(title: "Cancel", action: { finish(nil) })
                            TextButton(title: "Save", name: "Save interaction", action: save).disabled(day == nil)
                        }
                    }
                } else {
                    PlainButton("Interaction \(interaction.on.short(today: store.today))") {
                        draft = stored
                    } label: {
                        HStack(alignment: .top, spacing: 0) {
                            Text(interaction.on.short(today: store.today)).type(13.5, 600).foregroundStyle(theme.text2)
                                .frame(width: 62, alignment: .leading)
                            VStack(alignment: .leading, spacing: 3) {
                                Text(interaction.note.isEmpty ? "No note" : interaction.note)
                                    .foregroundStyle(interaction.note.isEmpty ? theme.text3 : theme.text)
                                if let life = store.life, !interaction.topics.isEmpty {
                                    Text(titles(of: interaction.topics, in: life)).type(12.5).foregroundStyle(theme.text2)
                                }
                            }
                            .multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }.disabled(store.isUnreachable)
                }
            }
            .padding(.vertical, 9).overlay(alignment: .top) { if !isFirst { theme.line.frame(height: 1) } }
        }
    }
}

// MARK: Remembrance

/// What mattered this year? `docs/design.md` section 9.12.
private struct RemembranceScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let year: Int

    var body: some View {
        // What was just unmarked keeps its place while it can be undone.
        let notables = (life.notables + (store.unmarked.map { [$0] } ?? []))
            .filter { $0.markedOn.year == year }.sorted { $0.markedOn > $1.markedOn }
        let marked = notables.filter { $0.id != store.unmarked?.id }
        if notables.isEmpty {
            EmptyScreen(
                title: "Nothing marked Notable in \(String(year)).", text: "Mark what mattered, and it comes back at the end of the year."
            ) {}
        } else {
            strip(marked)
            TwoColumns {
                ScrollView {
                    VStack(spacing: 0) {
                        ForEach(notables) { notable in
                            if notable.id == store.unmarked?.id { undoRow } else { NotableRow(store: store, notable: notable) }
                        }
                    }.padding(.horizontal, 24)
                }.scrollIndicators(.never)
            } side: {
                VStack(alignment: .leading, spacing: 10) {
                    Text("By kind").type(14, 650)
                    ForEach(Notable.Kind.allCases, id: \.self) { kind in
                        let count = marked.count { $0.item.kind == kind }
                        HStack(spacing: 7) {
                            Icon(glyph: kind.glyph)
                            Text(kind.plural)
                            Spacer()
                            Text("\(count)").type(13.5, 650).foregroundStyle(count == 0 ? theme.text3 : theme.text)
                        }.foregroundStyle(theme.text2).frame(minHeight: 28)
                    }
                    Text("Used in").type(14, 650).padding(.top, 12)
                    PlainButton("Annual review of \(year)") { store.go(.annualReview(year)) } label: {
                        VStack(alignment: .leading, spacing: 0) {
                            Text(String(year)).type(12).foregroundStyle(theme.text2)
                            Text("Annual review").type(13.5, 650)
                        }
                        .padding(.vertical, 4).padding(.leading, 16)
                        .overlay(alignment: .leading) { theme.text3.frame(width: 4) }
                    }
                    Text("These come back when you write Highlights and Lessons at the end of the year.").type(14.5)
                        .foregroundStyle(theme.text3).lineSpacing(4).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }

    private func strip(_ notables: [Notable]) -> some View {
        HStack(spacing: 0) {
            HStack(spacing: 11) {
                Text("\(notables.count)").type(46, 700).kerning(-1.5).frame(height: 46).fixedSize()
                VStack(alignment: .leading, spacing: 0) {
                    Text(notables.count == 1 ? "thing that" : "things that").frame(height: 16)
                    Text("mattered in \(String(year))").frame(height: 16)
                }.foregroundStyle(theme.text2).fixedSize()
            }.accessibilityElement(children: .combine).frame(width: 230, alignment: .leading)
            GeometryReader { space in
                let days = CGFloat(Day(year: year, month: 1, day: 1)!.days(until: Day(year: year + 1, month: 1, day: 1)!))
                HStack(spacing: 0) {
                    ForEach(1...12, id: \.self) { month in
                        let first = Day(year: year, month: month, day: 1)!
                        let length = CGFloat(first.days(until: first.firstOfNextMonth))
                        let width = space.size.width * length / days - 3
                        VStack(alignment: .leading, spacing: 7) {
                            RoundedRectangle(cornerRadius: 2).fill(theme.raised).overlay(alignment: .topLeading) {
                                ForEach(notables.filter { $0.markedOn.month == month }) { notable in
                                    RoundedRectangle(cornerRadius: 2).fill(theme.notable).frame(width: 5, height: 26)
                                        .offset(x: CGFloat(notable.markedOn.dayOfMonth) / length * width - 3, y: -3)
                                }
                            }.frame(width: width, height: 20)
                            Text(first.monthName.prefix(3)).type(12).foregroundStyle(theme.text3).frame(height: 16)
                        }.padding(.trailing, 3)
                    }
                }
            }
            .frame(height: 43)
            .accessibilityHidden(true)
        }
        .padding(EdgeInsets(top: 12, leading: 24, bottom: 10, trailing: 24)).frame(height: 84)
    }

    private var undoRow: some View {
        HStack(spacing: 6) {
            Text("Unmarked.").foregroundStyle(theme.text2)
            PlainButton("Undo unmark") { Task { await store.undoUnmark() } } label: { Text("Undo").underline() }
            Spacer()
        }
        .frame(height: 90).overlay(alignment: .bottom) { theme.line.frame(height: 1) }
    }

    private struct NotableRow: View {
        @Environment(\.theme) private var theme
        let store: AppStore
        let notable: Notable
        var body: some View {
            // The note while it is being edited.
            Kept(
                store: store, name: "Note on \(notable.title)", id: notable.id.text, initial: String?.none,
                isTyped: { $0 != nil && $0 != notable.note }
            ) { $edit, finish in
                HStack(spacing: 18) {
                    VStack(alignment: .leading, spacing: 0) {
                        Text("\(notable.markedOn.dayOfMonth)").type(30, 700).kerning(-0.5).frame(height: 32)
                        Text(notable.markedOn.monthName).foregroundStyle(theme.text2)
                    }.frame(width: 84, alignment: .leading)
                    VStack(alignment: .leading, spacing: 5) {
                        if edit != nil {
                            let save = {
                                let note = (edit ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                                guard note.count <= Notable.maxNote else { return }
                                Task {
                                    let refusal = await store.change(notable.id.uuid) {
                                        (repository, _) async throws(ServerRefusal) in
                                        try await repository.setNote(note, of: notable.id)
                                    }
                                    finish(refusal)
                                }
                            }
                            HStack(spacing: 6) {
                                Field(
                                    name: "Note on \(notable.title)", text: Binding(get: { edit ?? "" }, set: { edit = $0 }),
                                    prompt: "Why it mattered", isInvalid: (edit ?? "").count > Notable.maxNote,
                                    startsFocused: true, submit: save)
                                TextButton(title: "Save", name: "Save note", action: save)
                                TextButton(title: "Cancel", action: { finish(nil) })
                            }
                        } else {
                            Text(notable.note.isEmpty ? notable.title : notable.note).type(18, 550).lineSpacing(3)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        HStack(spacing: 7) {
                            Icon(glyph: notable.item.kind.glyph)
                            Text(notable.item.kind.name)
                            PlainButton("Open \(notable.title)", action: open) {
                                Text(notable.title).type(13.5, 600).foregroundStyle(theme.text).lineLimit(1)
                            }.padding(.leading, 5)
                        }.foregroundStyle(theme.text2)
                        if let failure = store.failure, failure.subject == notable.id.uuid { ErrorLine(failure.message) }
                    }.frame(maxWidth: .infinity, alignment: .leading)
                    HStack(spacing: 6) {
                        let verb = notable.note.isEmpty ? "Add note" : "Edit note"
                        TextButton(title: verb, name: "\(verb), \(notable.title)") { edit = notable.note }
                        TextButton(title: "Unmark", name: "Unmark \(notable.title)") { Task { await store.unmark(notable) } }
                    }.disabled(store.isUnreachable)
                }
                .padding(.vertical, 20).overlay(alignment: .bottom) { theme.line.frame(height: 1) }
            }
        }

        private func open() {
            switch notable.item {
            case .goal(let id): if let goal = store.life?.alignment.goal(id) { store.open(goal) }
            case .project(let id):
                let alignment = store.life?.alignment
                if let project = alignment?.projects.first(where: { $0.id == id }), let goal = alignment?.goal(project.goal) {
                    store.open(.project(id), of: goal.aspiration)
                }
            case .action(let id):
                let action = store.life?.actions.first { $0.id == id }
                store.open(action?.completedOn ?? action?.doDate ?? notable.markedOn)
                store.selection = id
            case .neuroBit(let id):
                store.open(id)
            case .person(let id):
                store.open(id)
            }
        }
    }
}

extension Notable.Kind {
    var glyph: Icon.Glyph {
        switch self {
        case .goal: .goal
        case .project: .project
        case .action: .action
        case .neuroBit: .books
        case .person: .person
        }
    }
}
