import CoreGraphics
import LifeOSDomain

/// Where things go in the Day screen's content, which starts at the window's
/// left margin. Plain geometry, with no views.
struct DayLayout {
    static let listWidth: CGFloat = 650
    static let cardWidth: CGFloat = 362
    /// In a narrow window, the curves give up their room before the list does.
    static func curveGap(_ width: CGFloat) -> CGFloat { min(max(width - cardWidth - listWidth, 60), 140) }
    static let rowHeight: CGFloat = 29
    /// The row of the list that is at `y`, headings included.
    static func row(at y: CGFloat) -> Int { Int((y / rowHeight).rounded(.down)) }
    static let cardHeight: CGFloat = 78
    /// What a card is higher for each line under it: a Project that is due, and what its Tracker says.
    static let lineHeight: CGFloat = 20
    static let shortCardHeight: CGFloat = 52
    static let cardSpacing: CGFloat = 10
    static let cardsTop: CGFloat = 2

    struct Curve: Equatable {
        let start, end: CGPoint
        let hue: Hue
        let width: CGFloat
        let opacity: Double
    }

    let curves: [Curve]

    static func height(of card: DayPlan.GoalCard) -> CGFloat {
        cardHeight + CGFloat([card.due?.text, card.measure].count { $0 != nil }) * lineHeight
    }

    /// `width` is the content width. The Action list takes what is over 1152.
    init(plan: DayPlan, alignment: Alignment, entry: DailyEntry, selection: RecordID<Action>?, width: CGFloat) {
        let cardsX = width - Self.cardWidth
        let listEnd = cardsX - Self.curveGap(width)
        let selectedGoal = plan.actions.first { $0.id == selection }.flatMap(alignment.goal(servedBy:))?.id
        var middles: [CGFloat] = [], top = Self.cardsTop
        for card in plan.cards {
            middles.append(top + Self.height(of: card) / 2)
            top += Self.height(of: card) + Self.cardSpacing
        }
        var curves: [Curve] = []
        var y: CGFloat = 0
        for section in plan.sections {
            y += Self.rowHeight
            // A dropped Action does nothing for its Goal, and one that waits nothing today.
            guard section.isCounted else {
                y += Self.rowHeight * CGFloat(section.actions.count)
                continue
            }
            for action in section.actions {
                defer { y += Self.rowHeight }
                guard let goal = alignment.goal(servedBy: action),
                    let index = plan.cards.firstIndex(where: { $0.id == goal.id })
                else { continue }
                curves.append(
                    Curve(
                        start: CGPoint(x: listEnd, y: y + Self.rowHeight / 2),
                        end: CGPoint(x: cardsX, y: middles[index]),
                        hue: plan.cards[index].hue,
                        width: action.id == selection ? 4.5 : entry.isStarred(action.id) ? 3 : 2,
                        opacity: selectedGoal != nil && selectedGoal != goal.id ? 0.45 : action.isDone(by: entry.date) ? 0.6 : 1))
            }
        }
        self.curves = curves
    }
}
