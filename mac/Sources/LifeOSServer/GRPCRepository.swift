import Foundation
import GRPCCore
import GRPCNIOTransportHTTP2
import LifeOSDomain

/// The LifeOS server, over gRPC. It connects on the first call, and again
/// after the server goes away and comes back.
public final class GRPCRepository: LifeOSRepository {
    typealias Transport = HTTP2ClientTransport.Posix
    private let client: GRPCClient<Transport>
    private let connections: Task<Void, any Error>

    /// Bounds every call, so a dead server shows as unreachable soon.
    static let options: CallOptions = {
        var options = CallOptions.defaults
        options.timeout = .seconds(2)
        options.waitForReady = false
        return options
    }()

    public init(host: String, port: Int) throws {
        let client = try Self.client(host: host, port: port)
        self.client = client
        connections = Task { try await client.runConnections() }
    }

    static func client(host: String, port: Int) throws -> GRPCClient<Transport> {
        GRPCClient(
            transport: try .http2NIOPosix(
                target: .ipv4(address: host, port: port), transportSecurity: .plaintext))
    }

    deinit { connections.cancel() }

    var focus: Lifeos_V1_FocusService.Client<Transport> { .init(wrapping: client) }
    var alignment: Lifeos_V1_AlignmentService.Client<Transport> { .init(wrapping: client) }
    var cycles: Lifeos_V1_CycleService.Client<Transport> { .init(wrapping: client) }
    private var system: Lifeos_V1_SystemService.Client<Transport> { .init(wrapping: client) }

    public func ping() async throws(ServerRefusal) {
        try await ask {
            guard try await system.ping(.init(), options: Self.options).dbOk else {
                throw ServerRefusal(.unreachable, "The server cannot reach its database.")
            }
        }
    }

    var knowledgeZone: Lifeos_V1_KnowledgeService.Client<Transport> { .init(wrapping: client) }

    var searching: Lifeos_V1_SearchService.Client<Transport> { .init(wrapping: client) }

    /// Turns every failure into words. `thing` is what a save is about.
    func ask<T>(about thing: String = "record", _ call: () async throws -> T) async throws(ServerRefusal) -> T {
        do {
            return try await call()
        } catch let refusal as ServerRefusal {
            throw refusal
        } catch let error as RPCError {
            switch error.code {
            case .invalidArgument, .alreadyExists, .notFound, .failedPrecondition:
                throw ServerRefusal(.refused, Self.sentence(error.message))
            case .aborted:
                throw ServerRefusal(
                    .changedElsewhere, "Someone else changed this \(thing), so the change was not saved.")
            case .internalError:
                throw ServerRefusal(.refused, "The server hit an error. Try again.")
            default:
                throw ServerRefusal(.unreachable, "Could not reach the server.")
            }
        } catch {
            throw ServerRefusal(.unreachable, "Could not reach the server.")
        }
    }

    /// "item: a note is one line" as "A note is one line"
    private static func sentence(_ message: String) -> String {
        let text = message.replacing(#/^[a-z_]+(\[\d+\])?: /#, with: "")
        return text.prefix(1).uppercased() + text.dropFirst()
    }
}

// MARK: Actions

extension GRPCRepository {
    public func create(_ action: Action) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.createAction(
                .with {
                    $0.id = action.id.text
                    $0.title = action.title.text
                    $0.doDate = action.doDate.iso
                    $0.priority = Lifeos_V1_Priority(action.priority)
                    // Only a Project can be chosen. A Routine adds its own Actions.
                    if case .project(let project) = action.link { $0.projectID = project.text }
                    if let bit = action.neuroBit { $0.neurobitID = bit.text }
                    if let person = action.person { $0.personID = person.text }
                    if let time = action.time { $0.time = time.text }
                    if let deadline = action.deadline { $0.deadline = deadline.iso }
                }, options: Self.options)
        }
    }

    public func complete(_ id: RecordID<Action>, on day: Day) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.completeAction(.with { ($0.id, $0.on) = (id.text, day.iso) }, options: Self.options)
        }
    }

    public func reopen(_ id: RecordID<Action>) async throws(ServerRefusal) {
        try await ask { _ = try await focus.reopenAction(.with { $0.id = id.text }, options: Self.options) }
    }

    public func drop(_ id: RecordID<Action>, on day: Day) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.dropAction(.with { ($0.id, $0.on) = (id.text, day.iso) }, options: Self.options)
        }
    }

    public func rename(_ id: RecordID<Action>, to title: Title) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.renameAction(.with { ($0.id, $0.title) = (id.text, title.text) }, options: Self.options)
        }
    }

    public func prioritize(_ id: RecordID<Action>, _ priority: Priority) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.setActionPriority(
                .with { ($0.id, $0.priority) = (id.text, Lifeos_V1_Priority(priority)) }, options: Self.options)
        }
    }

    public func reschedule(_ id: RecordID<Action>, to day: Day, today: Day) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.rescheduleAction(
                .with { ($0.id, $0.to, $0.today) = (id.text, day.iso, today.iso) }, options: Self.options)
        }
    }

    public func change(_ ids: [RecordID<Action>], _ change: SharedChange, today: Day) async throws(ServerRefusal) -> [ActionBefore] {
        try await ask {
            let reply = try await focus.changeActions(
                .with {
                    $0.ids = ids.map(\.text)
                    switch change {
                    case .move(let day): $0.move = .with { ($0.to, $0.today) = (day.iso, today.iso) }
                    case .complete(let day): $0.completeOn = day.iso
                    case .drop(let day): $0.dropOn = day.iso
                    }
                }, options: Self.options)
            return try reply.before.map(ActionBefore.init)
        }
    }

    public func takeBack(_ before: [ActionBefore], today: Day) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.takeBackChange(
                .with { ($0.before, $0.today) = (before.map(Lifeos_V1_ActionBefore.init), today.iso) }, options: Self.options)
        }
    }

    public func setTime(_ time: TimeOfDay?, of action: RecordID<Action>) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.setActionTime(
                .with {
                    $0.id = action.text
                    if let time { $0.time = time.text }
                }, options: Self.options)
        }
    }

    public func setNote(_ note: String, of action: RecordID<Action>) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.setActionNote(.with { ($0.id, $0.note) = (action.text, note) }, options: Self.options)
        }
    }

    public func link(_ id: RecordID<Action>, to project: RecordID<Project>?) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.linkAction(
                .with {
                    $0.id = id.text
                    if let project { $0.projectID = project.text }
                }, options: Self.options)
        }
    }

    public func use(_ bit: RecordID<NeuroBit>?, for action: RecordID<Action>) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.setActionNeuroBit(
                .with {
                    $0.id = action.text
                    if let bit { $0.neurobitID = bit.text }
                }, options: Self.options)
        }
    }

    public func setPerson(_ person: RecordID<Person>?, of action: RecordID<Action>) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.setActionPerson(
                .with {
                    $0.id = action.text
                    if let person { $0.personID = person.text }
                }, options: Self.options)
        }
    }

    public func setDeadline(_ day: Day?, of action: RecordID<Action>) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.setActionDeadline(
                .with {
                    $0.id = action.text
                    if let day { $0.deadline = day.iso }
                }, options: Self.options)
        }
    }

    public func wait(_ action: RecordID<Action>, since day: Day?) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.setActionWaiting(
                .with {
                    $0.id = action.text
                    if let day { $0.since = day.iso }
                }, options: Self.options)
        }
    }

    public func setTopics(_ topics: [RecordID<Topic>], of action: RecordID<Action>) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.setActionTopics(
                .with { ($0.actionID, $0.topicIds) = (action.text, topics.map(\.text)) }, options: Self.options)
        }
    }

    public func addToday(_ routine: RecordID<Routine>, today: Day) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.addRoutineToday(
                .with {
                    ($0.routineID, $0.actionID) = (routine.text, RecordID<Action>().text)
                    ($0.today, $0.priority) = (today.iso, .p2)
                }, options: Self.options)
        }
    }

    public func planRoutines(today: Day) async throws(ServerRefusal) {
        try await ask { _ = try await focus.planRoutines(.with { $0.today = today.iso }, options: Self.options) }
    }
}

// MARK: Alignment

extension GRPCRepository {
    public func create(_ aspiration: LifeAspiration) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.createAspiration(
                .with { ($0.id, $0.title, $0.why) = (aspiration.id.text, aspiration.title, aspiration.why) },
                options: Self.options)
        }
    }

    public func set(isActive: Bool, of aspiration: RecordID<LifeAspiration>) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.setAspirationActivity(
                .with { ($0.aspirationID, $0.activity) = (aspiration.text, isActive ? .active : .inactive) },
                options: Self.options)
        }
    }

    public func create(_ goal: Goal) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.createGoal(
                .with {
                    ($0.id, $0.aspirationID) = (goal.id.text, goal.aspiration.text)
                    ($0.title, $0.target, $0.createdOn) = (goal.title, goal.target.iso, goal.createdOn.iso)
                    if let start = goal.startsOn { $0.startsOn = start.iso }
                }, options: Self.options)
        }
        if !goal.topics.isEmpty { try await setTopics(goal.topics, of: goal.id) }
        if goal.tracker != nil { try await saveMeasure(of: goal) }
    }

    public func save(_ goal: Goal) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.editGoal(
                .with {
                    ($0.goalID, $0.aspirationID) = (goal.id.text, goal.aspiration.text)
                    ($0.title, $0.target) = (goal.title, goal.target.iso)
                    if let start = goal.startsOn { $0.startsOn = start.iso }
                }, options: Self.options)
        }
        try await setTopics(goal.topics, of: goal.id)
        try await saveMeasure(of: goal)
    }

    private func saveMeasure(of goal: Goal) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.setGoalTracker(
                .with {
                    $0.goalID = goal.id.text
                    if let tracker = goal.tracker { $0.trackerID = tracker.text }
                    if let number = goal.numberToReach { $0.numberToReach = number }
                }, options: Self.options)
        }
    }

    public func create(_ project: Project) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.createProject(
                .with {
                    ($0.id, $0.goalID) = (project.id.text, project.goal.text)
                    ($0.title, $0.target) = (project.title, project.target.iso)
                }, options: Self.options)
        }
    }

    public func save(_ project: Project) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.editProject(
                .with { ($0.projectID, $0.title, $0.target) = (project.id.text, project.title, project.target.iso) },
                options: Self.options)
        }
    }

    public func create(_ routine: Routine) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.createRoutine(
                .with {
                    ($0.id, $0.title) = (routine.id.text, routine.title)
                    if let goal = routine.goal { $0.goalID = goal.text }
                    $0.createdOn = routine.createdOn.iso
                    if let start = routine.startsOn { $0.startsOn = start.iso }
                    let days = routine.days.fields
                    $0.weekdays = days.weekdays
                    if let day = days.monthDay { $0.monthDay = day }
                }, options: Self.options)
        }
    }

    public func save(_ routine: Routine) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.editRoutine(
                .with {
                    ($0.routineID, $0.title) = (routine.id.text, routine.title)
                    if let start = routine.startsOn { $0.startsOn = start.iso }
                    let days = routine.days.fields
                    $0.weekdays = days.weekdays
                    if let day = days.monthDay { $0.monthDay = day }
                }, options: Self.options)
        }
    }

    public func set(_ status: Goal.Status, of goal: RecordID<Goal>) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.setGoalStatus(
                .with { ($0.goalID, $0.status) = (goal.text, .init(status)) }, options: Self.options)
        }
    }

    @discardableResult public func drop(_ goal: RecordID<Goal>, on day: Day) async throws(ServerRefusal) -> Dropped {
        try await ask {
            try Dropped(
                try await alignment.dropGoal(
                    .with { ($0.goalID, $0.today) = (goal.text, day.iso) }, options: Self.options).dropped)
        }
    }

    @discardableResult public func drop(_ project: RecordID<Project>, on day: Day) async throws(ServerRefusal) -> Dropped {
        try await ask {
            try Dropped(
                try await alignment.dropProject(
                    .with { ($0.projectID, $0.today) = (project.text, day.iso) }, options: Self.options).dropped)
        }
    }

    @discardableResult public func drop(_ routine: RecordID<Routine>, on day: Day) async throws(ServerRefusal) -> Dropped {
        try await ask {
            try Dropped(
                try await alignment.dropRoutine(
                    .with { ($0.routineID, $0.today) = (routine.text, day.iso) }, options: Self.options).dropped)
        }
    }

    public func takeBack(_ dropped: Dropped) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.takeBackDrop(.with { $0.dropped = .init(dropped) }, options: Self.options)
        }
    }

    public func set(_ status: Project.Status, of project: RecordID<Project>) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.setProjectStatus(
                .with { ($0.projectID, $0.status) = (project.text, .init(status)) }, options: Self.options)
        }
    }

    public func set(_ status: Routine.Status, of routine: RecordID<Routine>) async throws(ServerRefusal) {
        try await ask {
            _ = try await alignment.setRoutineStatus(
                .with { ($0.routineID, $0.status) = (routine.text, .init(status)) }, options: Self.options)
        }
    }

    public func setTopics(_ topics: [RecordID<Topic>], of goal: RecordID<Goal>) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.setGoalTopics(
                .with { ($0.goalID, $0.topicIds) = (goal.text, topics.map(\.text)) }, options: Self.options)
        }
    }

    public func pillars() async throws(ServerRefusal) -> PillarsAndPurpose {
        try await ask {
            let stored = try await alignment.getPillars(.init(), options: Self.options).pillarsAndPurpose
            return PillarsAndPurpose(purpose: stored.purpose, pillars: stored.pillars, version: stored.version)
        }
    }

    public func save(_ pillars: PillarsAndPurpose) async throws(ServerRefusal) {
        try await ask(about: "Purpose") {
            _ = try await alignment.setPillars(
                .with {
                    ($0.purpose, $0.pillars, $0.expectedVersion) = (pillars.purpose, pillars.pillars, pillars.version)
                }, options: Self.options)
        }
    }

    public func guidingPrinciples() async throws(ServerRefusal) -> GuidingPrinciples {
        try await ask {
            let stored = try await alignment.getGuidingPrinciples(.init(), options: Self.options).guidingPrinciples
            return GuidingPrinciples(text: stored.text, version: stored.version)
        }
    }

    public func save(_ principles: GuidingPrinciples) async throws(ServerRefusal) {
        try await ask(about: "page") {
            _ = try await alignment.setGuidingPrinciples(
                .with { ($0.text, $0.expectedVersion) = (principles.text, principles.version) }, options: Self.options)
        }
    }
}

// MARK: Days, reviews, and DuoCycles

extension GRPCRepository {
    public func save(_ entry: DailyEntry) async throws(ServerRefusal) -> DailyEntry {
        try await ask(about: "day") {
            let reply = try await cycles.saveDailyEntry(
                .with {
                    $0.date = entry.date.iso
                    $0.successIds = entry.success.map(\.text)
                    $0.reflection = entry.reflection
                    $0.expectedVersion = entry.version
                }, options: Self.options)
            return try DailyEntry(reply.dailyEntry)
        }
    }

    public func save(_ review: WeeklyReview) async throws(ServerRefusal) -> WeeklyReview {
        try await ask(about: "review") {
            let reply = try await cycles.saveWeeklyReview(
                .with {
                    $0.week = review.week.iso
                    $0.doneSteps = ReviewStep.allCases.filter(review.done.contains).map(Lifeos_V1_ReviewStep.init)
                    ($0.notes, $0.completed, $0.expectedVersion) = (review.notes, review.isComplete, review.version)
                }, options: Self.options)
            return try WeeklyReview(reply.weeklyReview)
        }
    }

    public func save(_ review: AnnualReview) async throws(ServerRefusal) -> AnnualReview {
        try await ask(about: "review") {
            let reply = try await cycles.saveAnnualReview(
                .with {
                    $0.year = Int32(review.year)
                    ($0.highlights, $0.lessons, $0.nextFocus) = (review.highlights, review.lessons, review.nextFocus)
                    ($0.completed, $0.expectedVersion) = (review.isComplete, review.version)
                }, options: Self.options)
            return AnnualReview(reply.annualReview)
        }
    }

    public func save(_ review: DuoCycleReview, today: Day) async throws(ServerRefusal) -> DuoCycleReview {
        try await ask(about: "review") {
            let reply = try await cycles.saveDuoCycleReview(
                .with {
                    ($0.duoCycleID, $0.today) = (review.cycle.text, today.iso)
                    ($0.notes, $0.completed, $0.expectedVersion) = (review.notes, review.isComplete, review.version)
                }, options: Self.options)
            return try DuoCycleReview(reply.review)
        }
    }

    public func create(_ cycle: DuoCycle) async throws(ServerRefusal) {
        try await ask {
            _ = try await cycles.createDuoCycle(
                .with {
                    ($0.id, $0.start) = (cycle.id.text, cycle.start.iso)
                    $0.priorities = cycle.priorities.map(Lifeos_V1_DuoPriority.init)
                }, options: Self.options)
        }
    }

    public func save(_ cycle: DuoCycle, today: Day) async throws(ServerRefusal) {
        try await ask(about: "DuoCycle") {
            _ = try await cycles.saveDuoCycle(
                .with {
                    ($0.id, $0.today, $0.expectedVersion) = (cycle.id.text, today.iso, cycle.version)
                    ($0.start, $0.priorities) = (cycle.start.iso, cycle.priorities.map(Lifeos_V1_DuoPriority.init))
                }, options: Self.options)
        }
    }

    public func remove(_ cycle: DuoCycle, today: Day) async throws(ServerRefusal) {
        try await ask(about: "DuoCycle") {
            _ = try await cycles.removeDuoCycle(
                .with { ($0.id, $0.today, $0.expectedVersion) = (cycle.id.text, today.iso, cycle.version) },
                options: Self.options)
        }
    }
}

// MARK: Trackers

extension GRPCRepository {
    public func define(_ tracker: Tracker) async throws(ServerRefusal) {
        try await ask {
            _ = try await cycles.defineTracker(
                .with {
                    ($0.id, $0.name) = (tracker.id.text, tracker.name)
                    $0.kind = .with {
                        switch tracker.kind {
                        case .number(let unit, let decimals):
                            $0.number = .with { ($0.unit, $0.decimals) = (unit, UInt32(decimals)) }
                        case .scale: $0.scale = .init()
                        case .yesNo: $0.yesNo = .init()
                        }
                    }
                }, options: Self.options)
        }
    }

    public func save(_ tracker: Tracker) async throws(ServerRefusal) {
        try await ask(about: "Tracker") {
            _ = try await cycles.saveTracker(
                .with {
                    ($0.id, $0.name, $0.archived) = (tracker.id.text, tracker.name, tracker.isArchived)
                    ($0.position, $0.expectedVersion) = (UInt32(tracker.position), tracker.version)
                }, options: Self.options)
        }
    }

    public func record(_ value: TrackedValue?, for tracker: RecordID<Tracker>, on day: Day, today: Day)
        async throws(ServerRefusal)
    {
        try await ask {
            guard let value else {
                _ = try await cycles.clearValue(
                    .with { ($0.trackerID, $0.on) = (tracker.text, day.iso) }, options: Self.options)
                return
            }
            _ = try await cycles.recordValue(
                .with {
                    ($0.trackerID, $0.on, $0.today) = (tracker.text, day.iso, today.iso)
                    $0.value = .with {
                        switch value {
                        case .number(let text): $0.number = text
                        case .scale(let point): $0.scale = UInt32(point)
                        case .yesNo(let yes): $0.yesNo = yes
                        }
                    }
                }, options: Self.options)
        }
    }
}

// MARK: Knowledge

extension GRPCRepository {
    public func create(_ topic: Topic) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.createTopic(
                .with { ($0.id, $0.title, $0.description_p) = (topic.id.text, topic.title, topic.details) },
                options: Self.options)
        }
    }

    public func save(_ topic: Topic) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.updateTopic(
                .with { ($0.id, $0.title, $0.description_p) = (topic.id.text, topic.title, topic.details) },
                options: Self.options)
        }
    }

    public func create(_ bit: NeuroBit) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.createNeuroBit(
                .with {
                    ($0.id, $0.title, $0.kind) = (bit.id.text, bit.title, .init(bit.kind))
                    ($0.url, $0.body, $0.topicIds) = (bit.url, bit.body, bit.topics.map(\.text))
                }, options: Self.options)
        }
    }

    @discardableResult public func save(_ bit: NeuroBit) async throws(ServerRefusal) -> NeuroBit {
        try await ask(about: "NeuroBit") {
            let reply = try await knowledgeZone.saveNeuroBit(
                .with {
                    ($0.id, $0.title, $0.expectedVersion) = (bit.id.text, bit.title, bit.version)
                    ($0.url, $0.body, $0.topicIds) = (bit.url, bit.body, bit.topics.map(\.text))
                    if let stage = bit.stage { $0.stage = .init(stage) }
                    if let rating = bit.rating { $0.rating = UInt32(rating) }
                }, options: Self.options)
            return try NeuroBit(reply.neurobit)
        }
    }

    public func create(_ person: Person) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.createPerson(
                .with {
                    ($0.id, $0.name, $0.note) = (person.id.text, person.name, person.note)
                    $0.topicIds = person.topics.map(\.text)
                }, options: Self.options)
        }
    }

    public func save(_ person: Person) async throws(ServerRefusal) {
        try await ask(about: "Person") {
            _ = try await knowledgeZone.savePerson(
                .with {
                    ($0.id, $0.name, $0.note) = (person.id.text, person.name, person.note)
                    ($0.topicIds, $0.expectedVersion) = (person.topics.map(\.text), person.version)
                }, options: Self.options)
        }
    }

    public func add(_ interaction: Interaction) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.addInteraction(
                .with {
                    ($0.id, $0.personID) = (interaction.id.text, interaction.person.text)
                    ($0.on, $0.note, $0.topicIds) = (interaction.on.iso, interaction.note, interaction.topics.map(\.text))
                }, options: Self.options)
        }
    }

    public func edit(_ interaction: Interaction) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.editInteraction(
                .with {
                    ($0.id, $0.on, $0.note) = (interaction.id.text, interaction.on.iso, interaction.note)
                    $0.topicIds = interaction.topics.map(\.text)
                }, options: Self.options)
        }
    }

    public func mark(_ notable: Notable) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.markNotable(
                .with {
                    ($0.id, $0.today, $0.note) = (notable.id.text, notable.markedOn.iso, notable.note)
                    $0.item = .init(notable.item)
                }, options: Self.options)
        }
    }

    public func setNote(_ note: String, of notable: RecordID<Notable>) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.editNotable(
                .with { ($0.id, $0.note) = (notable.text, note) }, options: Self.options)
        }
    }

    public func unmark(_ notable: RecordID<Notable>) async throws(ServerRefusal) {
        try await ask {
            _ = try await knowledgeZone.unmarkNotable(.with { $0.id = notable.text }, options: Self.options)
        }
    }
}
