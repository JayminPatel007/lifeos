/// Why the server did not do what was asked, in words to show.
public struct ServerRefusal: Error, Equatable {
    public enum Reason: Equatable, Sendable { case refused, changedElsewhere, unreachable }
    public let reason: Reason
    public let message: String
    public init(_ reason: Reason, _ message: String) { (self.reason, self.message) = (reason, message) }
}

public protocol ActionRepository: Sendable {
    func create(_ action: Action) async throws(ServerRefusal)
    /// Of two days, a done Action keeps the earlier.
    func complete(_ id: RecordID<Action>, on day: Day) async throws(ServerRefusal)
    /// Makes a done or dropped Action open again.
    func reopen(_ id: RecordID<Action>) async throws(ServerRefusal)
    func drop(_ id: RecordID<Action>, on day: Day) async throws(ServerRefusal)
    func rename(_ id: RecordID<Action>, to title: Title) async throws(ServerRefusal)
    func prioritize(_ id: RecordID<Action>, _ priority: Priority) async throws(ServerRefusal)
    /// Without a time, clears it.
    func setTime(_ time: TimeOfDay?, of action: RecordID<Action>) async throws(ServerRefusal)
    /// An empty one clears it.
    func setNote(_ note: String, of action: RecordID<Action>) async throws(ServerRefusal)
    /// Without a day, clears it.
    func setDeadline(_ day: Day?, of action: RecordID<Action>) async throws(ServerRefusal)
    /// `nil` when it is about nobody.
    func setPerson(_ person: RecordID<Person>?, of action: RecordID<Action>) async throws(ServerRefusal)
    /// `nil` when it waits for nobody. One that waits already keeps the earlier day.
    func wait(_ action: RecordID<Action>, since day: Day?) async throws(ServerRefusal)
    /// A Do Date before `today` keeps the Action, and its star.
    func reschedule(_ id: RecordID<Action>, to day: Day, today: Day) async throws(ServerRefusal)
    /// Changes all of them, or none. Returns what each was that changed.
    func change(_ ids: [RecordID<Action>], _ change: SharedChange, today: Day) async throws(ServerRefusal) -> [ActionBefore]
    /// Takes back what one `change` did, all of it or nothing.
    func takeBack(_ before: [ActionBefore], today: Day) async throws(ServerRefusal)
    /// `nil` unlinks the Action.
    func link(_ id: RecordID<Action>, to project: RecordID<Project>?) async throws(ServerRefusal)
    /// `nil` when the Action needs none.
    func use(_ bit: RecordID<NeuroBit>?, for action: RecordID<Action>) async throws(ServerRefusal)
    func setTopics(_ topics: [RecordID<Topic>], of action: RecordID<Action>) async throws(ServerRefusal)
    func addToday(_ routine: RecordID<Routine>, today: Day) async throws(ServerRefusal)
    /// Puts each Routine that comes on `today` on its list, once.
    func planRoutines(today: Day) async throws(ServerRefusal)
}

/// Life Aspirations, Goals, Projects, Routines, and the Pillars.
public protocol AlignmentRepository: Sendable {
    func create(_ aspiration: LifeAspiration) async throws(ServerRefusal)
    func set(isActive: Bool, of aspiration: RecordID<LifeAspiration>) async throws(ServerRefusal)
    /// Stores a Goal that is not started, then its Topics and its Tracker.
    func create(_ goal: Goal) async throws(ServerRefusal)
    /// Stores the title, target, Life Aspiration, Topics, and Tracker.
    func save(_ goal: Goal) async throws(ServerRefusal)
    func create(_ project: Project) async throws(ServerRefusal)
    /// Stores the title and the target.
    func save(_ project: Project) async throws(ServerRefusal)
    func create(_ routine: Routine) async throws(ServerRefusal)
    /// Stores the title and the days.
    func save(_ routine: Routine) async throws(ServerRefusal)
    /// Refuses `.dropped`, which is what `drop` does.
    func set(_ status: Goal.Status, of goal: RecordID<Goal>) async throws(ServerRefusal)
    /// Refuses `.dropped`, which is what `drop` does.
    func set(_ status: Project.Status, of project: RecordID<Project>) async throws(ServerRefusal)
    /// Refuses `.dropped`, which is what `drop` does.
    func set(_ status: Routine.Status, of routine: RecordID<Routine>) async throws(ServerRefusal)
    /// Drops its Projects that are not over, and every open Action that serves it, too.
    @discardableResult func drop(_ goal: RecordID<Goal>, on day: Day) async throws(ServerRefusal) -> Dropped
    /// Drops its open Actions too.
    @discardableResult func drop(_ project: RecordID<Project>, on day: Day) async throws(ServerRefusal) -> Dropped
    /// Drops its open Actions too.
    @discardableResult func drop(_ routine: RecordID<Routine>, on day: Day) async throws(ServerRefusal) -> Dropped
    /// Brings back what is still dropped, as it was before.
    func takeBack(_ dropped: Dropped) async throws(ServerRefusal)
    func setTopics(_ topics: [RecordID<Topic>], of goal: RecordID<Goal>) async throws(ServerRefusal)
    func pillars() async throws(ServerRefusal) -> PillarsAndPurpose
    func save(_ pillars: PillarsAndPurpose) async throws(ServerRefusal)
    func guidingPrinciples() async throws(ServerRefusal) -> GuidingPrinciples
    func save(_ principles: GuidingPrinciples) async throws(ServerRefusal)
}

/// Saves of a versioned record fail with `changedElsewhere` when the stored
/// version is newer. A save of a day or a review returns it as stored, with the
/// version that the next save needs.
public protocol CycleRepository: Sendable {
    @discardableResult func save(_ entry: DailyEntry) async throws(ServerRefusal) -> DailyEntry
    @discardableResult func save(_ review: WeeklyReview) async throws(ServerRefusal) -> WeeklyReview
    @discardableResult func save(_ review: AnnualReview) async throws(ServerRefusal) -> AnnualReview
    /// Refused until the DuoCycle is over.
    @discardableResult func save(_ review: DuoCycleReview, today: Day) async throws(ServerRefusal) -> DuoCycleReview
    func create(_ cycle: DuoCycle) async throws(ServerRefusal)
    /// Its start and its priorities.
    func save(_ cycle: DuoCycle, today: Day) async throws(ServerRefusal)
    /// Only until it begins. `create` with the same one brings it back.
    func remove(_ cycle: DuoCycle, today: Day) async throws(ServerRefusal)
}

public protocol TrackerRepository: Sendable {
    func define(_ tracker: Tracker) async throws(ServerRefusal)
    func save(_ tracker: Tracker) async throws(ServerRefusal)
    /// `nil` clears the day's value.
    func record(_ value: TrackedValue?, for tracker: RecordID<Tracker>, on day: Day, today: Day)
        async throws(ServerRefusal)
}

public protocol KnowledgeRepository: Sendable {
    func create(_ topic: Topic) async throws(ServerRefusal)
    func save(_ topic: Topic) async throws(ServerRefusal)
    func create(_ bit: NeuroBit) async throws(ServerRefusal)
    @discardableResult func save(_ bit: NeuroBit) async throws(ServerRefusal) -> NeuroBit
    func create(_ person: Person) async throws(ServerRefusal)
    func save(_ person: Person) async throws(ServerRefusal)
    func add(_ interaction: Interaction) async throws(ServerRefusal)
    func edit(_ interaction: Interaction) async throws(ServerRefusal)
    func mark(_ notable: Notable) async throws(ServerRefusal)
    func setNote(_ note: String, of notable: RecordID<Notable>) async throws(ServerRefusal)
    func unmark(_ notable: RecordID<Notable>) async throws(ServerRefusal)
}

/// Reads what a screen shows, across every aggregate.
public protocol ScreenReader: Sendable {
    /// Succeeds when the server and its database answer.
    func ping() async throws(ServerRefusal)
    /// `week` is a Monday whose Actions are needed too, whatever became of them.
    func life(today: Day, week: Day) async throws(ServerRefusal) -> LifeData
    func day(_ day: Day, in life: LifeData) async throws(ServerRefusal) -> DaySnapshot
    func week(_ monday: Day, in life: LifeData) async throws(ServerRefusal) -> WeekSnapshot
    func year(_ year: Int, in life: LifeData) async throws(ServerRefusal) -> YearSnapshot
    /// Every Tracker over each of the weeks that start on `mondays`.
    func trackerWeeks(of cycle: DuoCycle?, today: Day) async throws(ServerRefusal) -> TrackerWeeks
    func knowledge() async throws(ServerRefusal) -> KnowledgeData
    /// Every Action of `project`, whatever became of it, however long ago.
    func actions(in project: RecordID<Project>) async throws(ServerRefusal) -> [Action]
    /// What has every word of `query`, the best first.
    func search(_ query: String) async throws(ServerRefusal) -> SearchResult
    /// The weeks of `cycle` whose review is complete.
    func completedReviews(in cycle: DuoCycle) async throws(ServerRefusal) -> Set<Day>
}

public typealias LifeOSRepository = ActionRepository & AlignmentRepository & CycleRepository & TrackerRepository
    & KnowledgeRepository & ScreenReader
