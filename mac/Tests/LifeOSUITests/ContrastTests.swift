import LifeOSDomain
import SwiftUI
import Testing

@testable import LifeOSUI

/// The contrast of WCAG 2.2, from 1 to 21.
private func contrast(_ a: Color, _ b: Color) -> Double {
    func luminance(_ color: Color) -> Double {
        let c = color.resolve(in: EnvironmentValues())
        return 0.2126 * Double(c.linearRed) + 0.7152 * Double(c.linearGreen) + 0.0722 * Double(c.linearBlue)
    }
    let (x, y) = (luminance(a), luminance(b))
    return (max(x, y) + 0.05) / (min(x, y) + 0.05)
}
private let textMinimum = 4.5, markMinimum = 3.0
private let themes = [Theme.dark, .light]

extension Theme {
    fileprivate var plain: [Color] { [bg, panel, raised] }
    fileprivate var cards: [Color] { Hue.allCases.map(card) }
    fileprivate var chips: [Color] { Hue.allCases.map(chip) }
}

@Test(arguments: themes) func textCanBeRead(theme: Theme) {
    for surface in theme.plain {
        for color in [theme.text, theme.text2, theme.text3, theme.attention, theme.error, theme.done] {
            #expect(contrast(color, surface) >= textMinimum)
        }
    }
    for surface in theme.cards {
        for color in [theme.text, theme.text2, theme.attention] { #expect(contrast(color, surface) >= textMinimum) }
    }
    for surface in theme.chips { #expect(contrast(theme.text, surface) >= textMinimum) }
    #expect(contrast(theme.text, theme.offline) >= textMinimum)
    #expect(contrast(theme.text, theme.highlight) >= textMinimum)
    #expect(contrast(theme.onAccent, theme.accent) >= textMinimum)
    #expect(contrast(theme.onAccent, theme.accentHover) >= textMinimum)
}

@Test(arguments: themes) func marksCanBeSeen(theme: Theme) {
    for surface in theme.plain {
        for color in [theme.star, theme.notable, theme.accent, theme.text3, theme.hue(nil)] {
            #expect(contrast(color, surface) >= markMinimum)
        }
        for hue in Hue.allCases { #expect(contrast(theme.hue(hue), surface) >= markMinimum) }
    }
    for surface in theme.chips { #expect(contrast(theme.star, surface) >= markMinimum) }
}

@Test(arguments: themes) func theDaysOnAGoalCardCanBeSeenAndTheirCountsRead(theme: Theme) {
    for hue in Hue.allCases {
        // A card with nothing planned has the background of the screen.
        for card in [theme.card(hue), theme.bg] {
            #expect(contrast(theme.hue(hue), card) >= markMinimum)
            #expect(contrast(theme.text3, card) >= markMinimum)
        }
        #expect(contrast(theme.onHue, theme.hue(hue)) >= textMinimum)
    }
}
