/// The screen of one Life Aspiration: what feeds each Goal, and what is missing?
public struct AspirationPlan: Equatable, Sendable {
    public enum Child: Equatable, Sendable {
        case project(Project), routine(Routine)
        public var title: String {
            switch self {
            case .project(let project): project.title
            case .routine(let routine): routine.title
            }
        }
    }
    public struct Branch: Equatable, Sendable {
        public let goal: Goal
        /// Projects by target, with the completed ones and then the dropped ones last, then Routines, with the
        /// dropped ones last.
        public let children: [Child]
        let isResting: Bool
        /// A Routine is as quiet as its Goal and its Life Aspiration.
        public func isActive(_ child: Child) -> Bool {
            switch child {
            case .project(let project): project.isActive
            case .routine(let routine): routine.isActive && goal.isActive && !isResting
            }
        }
    }
    /// By status, then target.
    public let goals: [Branch]

    private static func place(of project: Project) -> Int {
        switch project.status {
        case .planned, .active, .onHold: 0
        case .completed: 1
        case .dropped: 2
        }
    }

    public init(_ life: LifeData, _ aspiration: LifeAspiration) {
        goals = life.alignment.goals.filter { $0.aspiration == aspiration.id }
            .sorted { ($0.status, $0.target) < ($1.status, $1.target) }
            .map { goal in
                Branch(
                    goal: goal,
                    children: life.alignment.projects.filter { $0.goal == goal.id }
                        .sorted { (Self.place(of: $0), $0.target) < (Self.place(of: $1), $1.target) }
                        .map(Child.project)
                        + life.alignment.routines.filter { $0.goal == goal.id && $0.status != .dropped }.map(Child.routine)
                        + life.alignment.routines.filter { $0.goal == goal.id && $0.status == .dropped }.map(Child.routine),
                    isResting: !aspiration.isActive)
            }
    }
}
