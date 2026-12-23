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
        /// Projects by target with the completed ones last, then Routines.
        public let children: [Child]
        /// A Routine is as quiet as its Goal.
        public func isActive(_ child: Child) -> Bool {
            switch child {
            case .project(let project): project.isActive
            case .routine(let routine): routine.isActive && goal.isActive
            }
        }
    }
    /// By status, then target.
    public let goals: [Branch]

    public init(_ life: LifeData, _ aspiration: LifeAspiration) {
        goals = life.alignment.goals.filter { $0.aspiration == aspiration.id }
            .sorted { ($0.status, $0.target) < ($1.status, $1.target) }
            .map { goal in
                Branch(
                    goal: goal,
                    children: life.alignment.projects.filter { $0.goal == goal.id }
                        .sorted { ($0.status == .completed ? 1 : 0, $0.target) < ($1.status == .completed ? 1 : 0, $1.target) }
                        .map(Child.project)
                        + life.alignment.routines.filter { $0.goal == goal.id }.map(Child.routine))
            }
    }
}
