import LifeOSDomain

/// Opens every screen by itself, to time it.
extension AppStore {
    public struct NotLoaded: Error, CustomStringConvertible {
        public let description: String
    }

    /// `draw` puts on the window what the store holds by then. Each time is from asking for a
    /// screen until its fresh data is drawn. `rest` lets the work of the screen before end.
    public func tour(
        rounds: Int, rest: () async -> Void, draw: () -> Void, took: (String, Duration) -> Void
    ) async throws(NotLoaded) {
        let clock = ContinuousClock()
        for _ in 0..<rounds {
            for (name, place, isZen) in stops {
                self.isZen = isZen
                // From a screen that has nothing in common with any of them.
                go(.remembrance(today.year))
                await opening?.value
                draw()
                await rest()
                let start = clock.now
                go(place)
                await opening?.value
                draw()
                took(name, start.duration(to: clock.now))
                if let loadFailure { throw NotLoaded(description: "could not open \(name): \(loadFailure)") }
            }
            isZen = false
            go(.topics)
            await opening?.value
            draw()
            await rest()
            let start = clock.now
            search = "e"
            await looking?.value
            draw()
            took("Search", start.duration(to: clock.now))
            if let searchFailure { throw NotLoaded(description: "could not search: \(searchFailure)") }
            search = ""
            go(.day(today))
            await opening?.value
            draw()
            // With the commands for an Action too.
            selection = plan?.actions.first?.id
            draw()
            await rest()
            let asked = clock.now
            togglePalette(in: nil)
            draw()
            took("Command palette", asked.duration(to: clock.now))
            if let newProject = command(.newProject, in: nil), newProject.applies {
                await rest()
                let asked = clock.now
                run(newProject)
                draw()
                took("Choosing a Goal", asked.duration(to: clock.now))
            }
            closePalette()
        }
    }

    private var stops: [(String, Place, isZen: Bool)] {
        var stops: [(String, Place)] = [
            ("Day", .day(today)), ("Week", .week(today.monday)), ("DuoCycle", .duoCycle), ("Year", .year(today.year)),
            ("Trackers", .trackers()), ("Alignment Zone", .overview), ("Topics", .topics), ("NeuroBits", .neuroBits), ("People", .people),
        ]
        if let aspiration = life?.alignment.goals.first?.aspiration { stops.append(("Life Aspiration", .aspiration(aspiration))) }
        return stops.map { ($0, $1, false) } + [("Day in zen mode", .day(today), true)]
    }
}
