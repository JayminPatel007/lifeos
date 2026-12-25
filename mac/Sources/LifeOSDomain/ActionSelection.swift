/// The rows that are selected in Day: one that the keyboard is on, and any others beside it.
public struct ActionSelection: Equatable, Sendable {
    public private(set) var ids: Set<RecordID<Action>>
    /// The one that the keyboard is on.
    public private(set) var lead: RecordID<Action>
    /// Where the rows start that ⇧ selects.
    private var anchor: RecordID<Action>

    public init(_ id: RecordID<Action>) { (ids, lead, anchor) = ([id], id, id) }
    /// Several, with the keyboard on the first. `nil` without any.
    public init?(_ rows: [RecordID<Action>]) {
        guard let first = rows.first else { return nil }
        (ids, lead, anchor) = (Set(rows), first, first)
    }

    public var isSeveral: Bool { ids.count > 1 }

    /// ⇧: selects every one of `rows` from where this selection started to `id`, in place of the ones that
    /// ⇧ selected before.
    public mutating func extend(to id: RecordID<Action>, in rows: [RecordID<Action>]) {
        guard let start = rows.firstIndex(of: anchor), let end = rows.firstIndex(of: id) else { return self = Self(id) }
        if let last = rows.firstIndex(of: lead) { ids.subtract(rows[min(start, last)...max(start, last)]) }
        ids.formUnion(rows[min(start, end)...max(start, end)])
        lead = id
    }

    /// ⌘: selects `id` too, or takes it out. The next of `rows` that is still selected then has the keyboard.
    public func toggling(_ id: RecordID<Action>, in rows: [RecordID<Action>]) -> Self? {
        var next = self
        if next.ids.insert(id).inserted {
            (next.lead, next.anchor) = (id, id)
            return next
        }
        next.ids.remove(id)
        let index = rows.firstIndex(of: id) ?? 0
        let order = rows.dropFirst(index) + rows.prefix(index).reversed()
        guard let near = order.first(where: next.ids.contains) else { return nil }
        if lead == id || anchor == id { (next.lead, next.anchor) = (near, near) }
        return next
    }

    /// What is left of it among `rows`.
    func among(_ rows: [RecordID<Action>]) -> Self? {
        let left = rows.filter(ids.contains)
        return left.count == ids.count ? self : Self(left)
    }
}
