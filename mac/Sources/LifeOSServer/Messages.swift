import LifeOSDomain

func unreadable(_ what: String) -> ServerRefusal {
    ServerRefusal(.refused, "The server sent \(what), which this app cannot read.")
}

extension RecordID {
    init(wire text: String) throws {
        guard let id = Self(text) else { throw unreadable("the id “\(text)”") }
        self = id
    }
}

extension Day {
    init(wire text: String) throws {
        guard let day = Day(iso: text) else { throw unreadable("the date “\(text)”") }
        self = day
    }
}

// MARK: Alignment

extension Alignment {
    init(_ m: Lifeos_V1_ListAlignmentResponse) throws {
        self.init(
            aspirations: try m.aspirations.map {
                LifeAspiration(
                    id: try RecordID(wire: $0.id), title: $0.title, why: $0.why, isActive: $0.activity == .active)
            },
            goals: try m.goals.map {
                Goal(
                    id: try RecordID(wire: $0.id), aspiration: try RecordID(wire: $0.aspirationID), title: $0.title,
                    target: try Day(wire: $0.target), status: try Goal.Status($0.status),
                    topics: try $0.topicIds.map { try RecordID(wire: $0) }, createdOn: try Day(wire: $0.createdOn),
                    tracker: $0.hasTrackerID ? try RecordID(wire: $0.trackerID) : nil,
                    numberToReach: $0.hasNumberToReach ? $0.numberToReach : nil,
                    startsOn: $0.hasStartsOn ? try Day(wire: $0.startsOn) : nil)
            },
            projects: try m.projects.map {
                Project(
                    id: try RecordID(wire: $0.id), goal: try RecordID(wire: $0.goalID), title: $0.title,
                    target: try Day(wire: $0.target), status: try Project.Status($0.status))
            },
            routines: try m.routines.map {
                Routine(
                    id: try RecordID(wire: $0.id), goal: $0.hasGoalID ? try RecordID(wire: $0.goalID) : nil, title: $0.title,
                    status: try Routine.Status($0.status), days: RoutineDays($0),
                    startsOn: $0.hasStartsOn ? try Day(wire: $0.startsOn) : nil, createdOn: try Day(wire: $0.createdOn))
            })
    }
}

extension Goal.Status {
    init(_ m: Lifeos_V1_GoalStatus) throws {
        switch m {
        case .active: self = .active
        case .notStarted: self = .notStarted
        case .completed: self = .completed
        case .dropped: self = .dropped
        default: throw unreadable("an unknown Goal status")
        }
    }
}
extension Lifeos_V1_GoalStatus {
    init(_ status: Goal.Status) {
        switch status {
        case .active: self = .active
        case .notStarted: self = .notStarted
        case .completed: self = .completed
        case .dropped: self = .dropped
        }
    }
}
extension Dropped {
    init(_ m: Lifeos_V1_Dropped) throws {
        self.init(
            goal: m.hasGoal ? .init(try RecordID(wire: m.goal.goalID), try Goal.Status(m.goal.status)) : nil,
            projects: try m.projects.map { .init(try RecordID(wire: $0.projectID), try Project.Status($0.status)) },
            routine: m.hasRoutine
                ? .init(try RecordID(wire: m.routine.routineID), try Routine.Status(m.routine.status)) : nil,
            actions: try m.actions.map { .init(try RecordID(wire: $0.actionID), star: $0.hasStar ? Int($0.star) : nil) })
    }
}
extension Lifeos_V1_Dropped {
    init(_ dropped: Dropped) {
        self = .with { m in
            if let goal = dropped.goal { m.goal = .with { ($0.goalID, $0.status) = (goal.id.text, .init(goal.status)) } }
            m.projects = dropped.projects.map { project in
                .with { ($0.projectID, $0.status) = (project.id.text, .init(project.status)) }
            }
            if let routine = dropped.routine {
                m.routine = .with { ($0.routineID, $0.status) = (routine.id.text, .init(routine.status)) }
            }
            m.actions = dropped.actions.map { action in
                .with {
                    $0.actionID = action.id.text
                    if let star = action.star { $0.star = UInt32(star) }
                }
            }
        }
    }
}
extension ActionBefore {
    init(_ m: Lifeos_V1_ActionBefore) throws {
        let was: Was =
            if m.hasMovedFrom {
                .on(try Day(wire: m.movedFrom))
            } else if m.hasCompletedOn {
                .done(on: try Day(wire: m.completedOn))
            } else if m.hasDroppedOn {
                .dropped(on: try Day(wire: m.droppedOn))
            } else {
                .open
            }
        self.init(try RecordID(wire: m.id), was, star: m.hasStar ? Int(m.star) : nil)
    }
}
extension Lifeos_V1_ActionBefore {
    init(_ before: ActionBefore) {
        self = .with {
            $0.id = before.id.text
            switch before.was {
            case .on(let day): $0.movedFrom = day.iso
            case .open: break
            case .done(let day): $0.completedOn = day.iso
            case .dropped(let day): $0.droppedOn = day.iso
            }
            if let star = before.star { $0.star = UInt32(star) }
        }
    }
}
extension Project.Status {
    init(_ m: Lifeos_V1_ProjectStatus) throws {
        switch m {
        case .planned: self = .planned
        case .active: self = .active
        case .onHold: self = .onHold
        case .completed: self = .completed
        case .dropped: self = .dropped
        default: throw unreadable("an unknown Project status")
        }
    }
}
extension Lifeos_V1_ProjectStatus {
    init(_ status: Project.Status) {
        switch status {
        case .planned: self = .planned
        case .active: self = .active
        case .onHold: self = .onHold
        case .completed: self = .completed
        case .dropped: self = .dropped
        }
    }
}
extension Routine.Status {
    init(_ m: Lifeos_V1_RoutineStatus) throws {
        switch m {
        case .active: self = .active
        case .paused: self = .paused
        case .dropped: self = .dropped
        default: throw unreadable("an unknown Routine status")
        }
    }
}
extension Lifeos_V1_RoutineStatus {
    init(_ status: Routine.Status) {
        switch status {
        case .active: self = .active
        case .paused: self = .paused
        case .dropped: self = .dropped
        }
    }
}

// MARK: Actions

extension Action {
    init(_ message: Lifeos_V1_Action) throws {
        guard let title = try? Title(message.title) else { throw unreadable("an Action without a title") }
        guard let priority = Priority(message.priority) else { throw unreadable("an unknown priority") }
        let link: Link =
            if message.hasProjectID {
                .project(try RecordID(wire: message.projectID))
            } else if message.hasRoutineID {
                .routine(try RecordID(wire: message.routineID))
            } else {
                .none
            }
        let time = message.hasTime ? TimeOfDay(written: message.time) : nil
        guard message.hasTime == (time != nil) else { throw unreadable("an unknown time") }
        var details = Details()
        details.note = message.note
        details.person = message.hasPersonID ? try RecordID(wire: message.personID) : nil
        details.deadline = message.hasDeadline ? try Day(wire: message.deadline) : nil
        details.waitingSince = message.hasWaitingSince ? try Day(wire: message.waitingSince) : nil
        self.init(
            id: try RecordID(wire: message.id), title: title, doDate: try Day(wire: message.doDate),
            priority: priority, completedOn: message.hasCompletedOn ? try Day(wire: message.completedOn) : nil,
            droppedOn: message.hasDroppedOn ? try Day(wire: message.droppedOn) : nil,
            link: link, neuroBit: message.hasNeurobitID ? try RecordID(wire: message.neurobitID) : nil,
            topics: try message.topicIds.map { try RecordID(wire: $0) }, time: time,
            passedDays: Set(try message.passedDays.map { try Day(wire: $0) }), details: details)
    }
}

extension Priority {
    init?(_ message: Lifeos_V1_Priority) {
        guard let match = Priority.allCases.first(where: { Lifeos_V1_Priority($0) == message }) else { return nil }
        self = match
    }
}

extension Lifeos_V1_Priority {
    package init(_ priority: Priority) {
        self =
            switch priority {
            case .urgent: .urgent
            case .scheduled: .scheduled
            case .p1: .p1
            case .p2: .p2
            case .p3: .p3
            case .p4: .p4
            case .quick: .quick
            case .reminder: .reminder
            }
    }
}

// MARK: Cycles

extension DailyEntry {
    init(_ message: Lifeos_V1_DailyEntry) throws {
        self.init(
            date: try Day(wire: message.date), success: try message.successIds.map { try RecordID(wire: $0) },
            reflection: message.reflection, version: message.version)
    }
}

extension DuoCycle {
    init(_ m: Lifeos_V1_DuoCycle) throws {
        self.init(
            id: try RecordID(wire: m.id), start: try Day(wire: m.start),
            priorities: try m.priorities.map {
                Priority(
                    title: $0.title, goal: $0.hasGoalID ? try RecordID(wire: $0.goalID) : nil, isAchieved: $0.achieved)
            }, version: m.version)
    }
}
extension Lifeos_V1_DuoPriority {
    init(_ priority: DuoCycle.Priority) {
        self.init()
        (title, achieved) = (priority.title, priority.isAchieved)
        if let goal = priority.goal { goalID = goal.text }
    }
}

extension Lifeos_V1_ReviewStep {
    init(_ step: ReviewStep) {
        switch step {
        case .pillars: self = .pillars
        case .aspirationsWithoutGoal: self = .aspirationsWithoutGoal
        case .stalledProjects: self = .stalledProjects
        case .priorities: self = .duoCyclePriorities
        case .planNextWeek: self = .planNextWeek
        }
    }
}
extension WeeklyReview {
    init(_ m: Lifeos_V1_WeeklyReview) throws {
        self.init(
            week: try Day(wire: m.week),
            done: Set(ReviewStep.allCases.filter { m.doneSteps.contains(Lifeos_V1_ReviewStep($0)) }),
            notes: m.notes, isComplete: m.completed, version: m.version)
    }
}
extension DuoCycleReview {
    init(_ m: Lifeos_V1_DuoCycleReview) throws {
        self.init(cycle: try RecordID(wire: m.duoCycleID), notes: m.notes, isComplete: m.completed, version: m.version)
    }
}
extension AnnualReview {
    init(_ m: Lifeos_V1_AnnualReview) {
        self.init(
            year: Int(m.year), highlights: m.highlights, lessons: m.lessons, nextFocus: m.nextFocus,
            isComplete: m.completed, version: m.version)
    }
}

// MARK: Trackers

extension Tracker {
    init(_ message: Lifeos_V1_Tracker) throws {
        let kind: Kind =
            switch message.kind.kind {
            case .number(let number): .number(unit: number.unit, decimals: Int(number.decimals))
            case .scale: .scale
            case .yesNo: .yesNo
            case nil: throw unreadable("a Tracker without a kind")
            }
        self.init(
            id: try RecordID(wire: message.id), name: message.name, kind: kind, isArchived: message.archived,
            position: Int(message.position), version: message.version)
    }
}

extension TrackerSummary {
    init(_ m: Lifeos_V1_TrackerSummary) throws {
        self.init(
            tracker: try RecordID(wire: m.trackerID), daysRecorded: Int(m.daysRecorded),
            average: m.hasAverage ? m.average : nil, yesDays: m.hasYesDays ? Int(m.yesDays) : nil)
    }
}

extension TrackedValue {
    init?(_ message: Lifeos_V1_TrackedValue) {
        switch message.value {
        case .number(let text): self = .number(text)
        case .scale(let point): self = .scale(Int(point))
        case .yesNo(let yes): self = .yesNo(yes)
        case nil: return nil
        }
    }
}

// MARK: Knowledge

extension Topic {
    init(_ m: Lifeos_V1_Topic) throws {
        self.init(id: try RecordID(wire: m.id), title: m.title, details: m.description_p)
    }
}

extension NeuroBit {
    init(_ m: Lifeos_V1_NeuroBit) throws {
        self.init(
            id: try RecordID(wire: m.id), title: m.title,
            kind: try Kind(m.kind, m.stage, rating: m.hasRating ? Int(m.rating) : nil), url: m.url, body: m.body,
            topics: try m.topicIds.map { try RecordID(wire: $0) }, version: m.version)
    }
}
extension NeuroBitSummary {
    init(_ m: Lifeos_V1_NeuroBitSummary) throws {
        self.init(
            id: try RecordID(wire: m.id), title: m.title,
            kind: try NeuroBit.Kind(m.kind, m.stage, rating: m.hasRating ? Int(m.rating) : nil))
    }
}
extension NeuroBit.Kind {
    init(_ kind: Lifeos_V1_NeuroBitKind, _ stage: Lifeos_V1_MediaStage, rating: Int?) throws {
        switch kind {
        case .note: self = .note
        case .document: self = .document
        case .media:
            guard let stage = NeuroBit.Stage.allCases.first(where: { Lifeos_V1_MediaStage($0) == stage }) else {
                throw unreadable("Media without a stage")
            }
            self = .media(stage, rating: rating)
        default: throw unreadable("a NeuroBit without a kind")
        }
    }
}
extension Lifeos_V1_NeuroBitKind {
    init(_ kind: NeuroBit.Kind) {
        switch kind {
        case .media: self = .media
        case .note: self = .note
        case .document: self = .document
        }
    }
}
extension Lifeos_V1_MediaStage {
    init(_ stage: NeuroBit.Stage) {
        switch stage {
        case .plan: self = .plan
        case .viewing: self = .viewing
        case .completed: self = .completed
        }
    }
}

extension Person {
    init(_ m: Lifeos_V1_Person) throws {
        self.init(
            id: try RecordID(wire: m.id), name: m.name, note: m.note,
            topics: try m.topicIds.map { try RecordID(wire: $0) }, version: m.version)
    }
}
extension Interaction {
    init(_ m: Lifeos_V1_Interaction) throws {
        self.init(
            id: try RecordID(wire: m.id), person: try RecordID(wire: m.personID), on: try Day(wire: m.on), note: m.note,
            topics: try m.topicIds.map { try RecordID(wire: $0) })
    }
}

extension Notable {
    init(_ m: Lifeos_V1_Notable) throws {
        let item: Item =
            switch m.item.kind {
            case .action: .action(try RecordID(wire: m.item.id))
            case .goal: .goal(try RecordID(wire: m.item.id))
            case .project: .project(try RecordID(wire: m.item.id))
            case .neuroBit: .neuroBit(try RecordID(wire: m.item.id))
            case .person: .person(try RecordID(wire: m.item.id))
            default: throw unreadable("a Notable of an unknown kind")
            }
        self.init(
            id: try RecordID(wire: m.id), item: item, title: m.itemTitle, markedOn: try Day(wire: m.markedOn),
            note: m.note)
    }
}
extension Lifeos_V1_NotableItem {
    init(_ item: Notable.Item) {
        self.init()
        switch item {
        case .action(let id): (kind, self.id) = (.action, id.text)
        case .goal(let id): (kind, self.id) = (.goal, id.text)
        case .project(let id): (kind, self.id) = (.project, id.text)
        case .neuroBit(let id): (kind, self.id) = (.neuroBit, id.text)
        case .person(let id): (kind, self.id) = (.person, id.text)
        }
    }
}

// MARK: Search

extension SearchResult.Hit {
    init(_ m: Lifeos_V1_SearchHit) throws {
        let item: Item =
            switch m.item {
            case .topicID(let id): .topic(try RecordID(wire: id))
            case .neurobitID(let id): .neuroBit(try RecordID(wire: id))
            case .personID(let id): .person(try RecordID(wire: id))
            case .lifeAspiration(let found):
                .lifeAspiration(try RecordID(wire: found.id), isActive: found.activity == .active)
            case .goal(let found):
                .goal(try RecordID(wire: found.id), of: try RecordID(wire: found.aspirationID), try .init(found.status))
            case .project(let found):
                .project(try RecordID(wire: found.id), of: try RecordID(wire: found.aspirationID), try .init(found.status))
            case .action(let found): .action(try .init(found))
            case .interaction(let found):
                .interaction(
                    try RecordID(wire: found.id), with: try RecordID(wire: found.personID), on: try Day(wire: found.on))
            case .reflectionDay(let day): .reflection(try Day(wire: day))
            case .reviewWeek(let monday): .weeklyReview(try Day(wire: monday))
            case .duoCycleReview(let found):
                .duoCycleReview(try RecordID(wire: found.duoCycleID), from: try Day(wire: found.start))
            case .reviewYear(let year): .annualReview(Int(year))
            case nil: throw unreadable("something it found")
            }
        self.init(item: item, title: m.title, excerpt: m.excerpt)
    }
}
extension SearchResult.FoundAction {
    init(_ m: Lifeos_V1_FoundAction) throws {
        self.init(
            id: try RecordID(wire: m.id), doDate: try Day(wire: m.doDate),
            completedOn: m.hasCompletedOn ? try Day(wire: m.completedOn) : nil,
            droppedOn: m.hasDroppedOn ? try Day(wire: m.droppedOn) : nil,
            waitingSince: m.hasWaitingSince ? try Day(wire: m.waitingSince) : nil)
    }
}

extension RoutineDays {
    init(_ message: Lifeos_V1_Routine) {
        self =
            (message.hasMonthDay ? MonthDay(Int(message.monthDay)) : nil).map(RoutineDays.monthly)
            ?? .weekly(Weekdays(iso: message.weekdays.map(Int.init)))
    }
    /// The two fields of a request, of which one at most is filled in.
    var fields: (weekdays: [UInt32], monthDay: UInt32?) {
        switch self {
        case .weekly(let days): (days.isoNumbers.map(UInt32.init), nil)
        case .monthly(let day): ([], UInt32(day.number))
        }
    }
}
