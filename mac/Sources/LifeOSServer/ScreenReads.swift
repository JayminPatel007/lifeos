import Foundation
import GRPCCore
import LifeOSDomain

extension GRPCRepository {
    public func life(today: Day, week: Day) async throws(ServerRefusal) -> LifeData {
        try await ask {
            async let records = alignment.listAlignment(.init(), options: Self.options)
            async let duoCycles = cycles.listDuoCycles(.init(), options: Self.options)
            async let actions = readActions(today: today, week: week)
            async let trackers = cycles.listTrackers(.init(), options: Self.options)
            async let topics = knowledgeZone.listTopics(.init(), options: Self.options)
            async let bits = knowledgeZone.listNeuroBitSummaries(.init(), options: Self.options)
            async let people = knowledgeZone.listPeople(.init(), options: Self.options)
            async let notables = knowledgeZone.listNotables(.init(), options: Self.options)
            async let recent = readRecentTrackers(until: today)

            return try await LifeData(
                today: today, alignment: Alignment(records), actions: actions.all, success: actions.success,
                duoCycles: duoCycles.duoCycles.map(DuoCycle.init), duoCycleReviews: duoCycles.reviews.map(DuoCycleReview.init),
                trackers: trackers.trackers.map(Tracker.init), topics: topics.topics.map { try Topic($0.topic) },
                neuroBits: bits.neurobits.map(NeuroBitSummary.init), people: people.people.map { try Person($0.person) },
                notables: notables.notables.map(Notable.init), lastDone: actions.lastDone, recentTrackers: recent)
        }
    }

    private func readRecentTrackers(until day: Day) async throws -> RecentTrackers {
        let days = RecentTrackers.days(until: day)
        let reply = try await cycles.summarizeTrackers(
            .with { ($0.from, $0.to) = (days.lowerBound.iso, days.upperBound.iso) }, options: Self.options)
        return RecentTrackers(
            until: day, summaries: try reply.trackers.map(TrackerSummary.init),
            latest: try reply.latest.compactMap { entry in
                try TrackedValue(entry.value).map {
                    RecentTrackers.Latest(tracker: try RecordID(wire: entry.trackerID), day: try Day(wire: entry.on), value: $0)
                }
            })
    }

    public func trackerWeeks(of cycle: DuoCycle?, today: Day) async throws(ServerRefusal) -> TrackerWeeks {
        try await ask {
            try await withThrowingTaskGroup(of: (Day, [TrackerSummary]).self) { [cycles] group in
                for monday in TrackerWeeks.mondays(of: cycle, today: today) {
                    group.addTask {
                        let reply = try await cycles.summarizeTrackers(
                            .with { ($0.from, $0.to) = (monday.iso, monday.adding(6).iso) }, options: Self.options)
                        return (monday, try reply.trackers.map(TrackerSummary.init))
                    }
                }
                return TrackerWeeks(of: cycle, try await group.reduce(into: [:]) { $0[$1.0] = $1.1 })
            }
        }
    }

    private typealias Actions = (all: [Action], success: Set<RecordID<Action>>, lastDone: [Action])

    /// Every open Action, and what was on a day of the last nine weeks, which
    /// hold a whole DuoCycle, or of `week`.
    private func readActions(today: Day, week: Day) async throws -> Actions {
        async let recent = readActions(from: today.adding(-63), to: max(today, today.monday.adding(6)))
        guard week < today.adding(-63) else { return try await recent }
        async let old = readActions(from: week, to: week.adding(6))
        let known = try await recent
        let ids = Set(known.all.map(\.id))
        return try await (known.all + old.all.filter { !ids.contains($0.id) }, known.success.union(old.success), known.lastDone)
    }

    private func readActions(from: Day, to: Day) async throws -> Actions {
        let reply = try await focus.listActions(
            .with { ($0.from, $0.to) = (from.iso, to.iso) }, options: Self.options)
        return (
            try reply.actions.map(Action.init), Set(try reply.successIds.map { try RecordID(wire: $0) }),
            try reply.lastDone.map(Action.init)
        )
    }

    public func day(_ day: Day, in life: LifeData) async throws(ServerRefusal) -> DaySnapshot {
        try await ask {
            async let entry = cycles.getDailyEntry(.with { $0.date = day.iso }, options: Self.options)
            async let values = cycles.listValues(
                .with { ($0.from, $0.to) = (day.adding(-DaySnapshot.earlierDays).iso, day.iso) }, options: Self.options)
            async let recent = day < life.today ? readRecentTrackers(until: day) : nil
            let entries = try await values.entries
            return try await DaySnapshot(
                life: life, day: day, entry: DailyEntry(entry.dailyEntry), values: read(entries.filter { $0.on == day.iso }),
                earlier: Dictionary(grouping: entries.filter { $0.on != day.iso }) { try RecordID(wire: $0.trackerID) }
                    .mapValues { $0.compactMap { TrackedValue($0.value) } },
                recentTrackers: recent)
        }
    }

    public func week(_ monday: Day, in life: LifeData) async throws(ServerRefusal) -> WeekSnapshot {
        try await ask {
            let reply = try await cycles.getWeeklyReview(.with { $0.week = monday.iso }, options: Self.options)
            guard reply.rollup.days.count == 7 else { throw unreadable("a week without seven days") }
            return WeekSnapshot(
                life: life, monday: monday, review: try WeeklyReview(reply.weeklyReview),
                days: try reply.rollup.days.map {
                    WeekSnapshot.DayRecord(
                        success: try $0.success.map { try RecordID(wire: $0.id) },
                        successDone: $0.success.count(where: \.done), reflection: $0.reflection,
                        values: try read($0.values))
                },
                trackers: try reply.rollup.trackers.map(TrackerSummary.init))
        }
    }

    public func year(_ year: Int, in life: LifeData) async throws(ServerRefusal) -> YearSnapshot {
        try await ask {
            async let before = readFocus(for: year)
            let reply = try await cycles.getAnnualReview(.with { $0.year = Int32(year) }, options: Self.options)
            let rollup = reply.rollup
            return try await YearSnapshot(
                life: life,
                review: AnnualReview(reply.annualReview),
                focus: before,
                actionsCompleted: Int(rollup.actionsCompleted),
                goalsCompleted: try rollup.goalsCompleted.map { try RecordID(wire: $0.id) },
                goalsDropped: try rollup.goalsDropped.map { try RecordID(wire: $0.id) },
                reviewsCompleted: Int(rollup.weeklyReviewsCompleted), weeks: Int(rollup.weeks),
                weeksSince: rollup.hasWeeksSince ? try Day(wire: rollup.weeksSince) : nil,
                trackers: try rollup.trackers.map {
                    let year = try TrackerSummary($0.summary)
                    guard $0.months.count == 12 else { throw unreadable("a year without twelve months") }
                    return YearSnapshot.TrackerYear(
                        summary: year,
                        months: $0.months.map { month in
                            let average = month.hasAverage ? month.average : nil
                            return .init(
                                summary: TrackerSummary(
                                    tracker: year.tracker, daysRecorded: Int(month.daysRecorded),
                                    average: month.hasYesDays ? nil : average,
                                    yesDays: month.hasYesDays ? Int(month.yesDays) : nil),
                                average: average.flatMap(Double.init))
                        })
                })
        }
    }

    /// The first year has no review before it.
    private func readFocus(for year: Int) async throws -> String {
        guard year > 1 else { return "" }
        return try await cycles.getAnnualReview(.with { $0.year = Int32(year - 1) }, options: Self.options)
            .annualReview.nextFocus.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    public func knowledge() async throws(ServerRefusal) -> KnowledgeData {
        try await ask {
            async let bits = knowledgeZone.listNeuroBits(.init(), options: Self.options)
            async let people = knowledgeZone.listPeople(.init(), options: Self.options)
            async let interactions = knowledgeZone.listInteractions(
                .with { $0.from = "0001-01-01" }, options: Self.options)
            return try await KnowledgeData(
                neuroBits: bits.neurobits.map(NeuroBit.init), people: people.people.map { try Person($0.person) },
                interactions: interactions.interactions.map(Interaction.init))
        }
    }

    public func actions(in project: RecordID<Project>) async throws(ServerRefusal) -> [Action] {
        try await ask {
            try await focus.listProjectActions(.with { $0.projectID = project.text }, options: Self.options)
                .actions.map(Action.init)
        }
    }

    public func search(_ query: String) async throws(ServerRefusal) -> SearchResult {
        try await ask {
            let reply = try await searching.search(.with { $0.query = query }, options: Self.options)
            return SearchResult(hits: try reply.hits.map(SearchResult.Hit.init), total: Int(reply.total))
        }
    }

    public func completedReviews(in cycle: DuoCycle) async throws(ServerRefusal) -> Set<Day> {
        try await ask {
            try await withThrowingTaskGroup(of: Day?.self) { [cycles] group in
                for week in cycle.weekStarts {
                    group.addTask {
                        try await cycles.getWeeklyReview(.with { $0.week = week.iso }, options: Self.options)
                            .weeklyReview.completed ? week : nil
                    }
                }
                return try await group.reduce(into: []) { if let week = $1 { $0.insert(week) } }
            }
        }
    }

    private func read(_ entries: [Lifeos_V1_TrackerEntry]) throws -> [RecordID<Tracker>: TrackedValue] {
        try entries.reduce(into: [:]) { $0[try RecordID(wire: $1.trackerID)] = TrackedValue($1.value) }
    }
}
