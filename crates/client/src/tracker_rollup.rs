//! How the Week and Year views write what a Tracker recorded: one day's
//! value, a period's summary, and a year's twelve months as a row of bars.

use std::sync::Arc;

use domain::{
    Decimal, TrackedValue, Tracker, TrackerId, TrackerKind, TrackerSummary, TrackerTally,
};
use egui::accesskit::Role;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align2, Color32, FontId, Galley, Rect, Sense, Ui, WidgetInfo, pos2, vec2};

use crate::trackers::{ARCHIVED_STRENGTH, kind_color};

pub const NAME_SIZE: f32 = 13.5;
pub const NOTE_SIZE: f32 = 12.5;
/// The space between a Tracker's name and its summary.
const NAME_GAP: f32 = 8.0;
/// The space between an archived Tracker's name and "archived".
const ARCHIVED_GAP: f32 = 6.0;
const BARS_HEIGHT: f32 = 18.0;
const BAR_GAP: f32 = 3.0;
/// A month with a value never paints shorter, so a month of zeros still
/// shows, unlike a month with no value.
const MIN_BAR: f32 = 2.0;
/// The faint mark where a month with no value has no bar.
const GAP_MARK: f32 = 1.0;
const INITIALS_SIZE: f32 = 9.5;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// One value as a day's row shows it, "7.5 h", "4/5", or "yes", and as a
/// screen reader says it, "7.5 h", "4 of 5", or "yes".
pub fn value_text(tracker: &Tracker, value: TrackedValue) -> (String, String) {
    match value {
        TrackedValue::Number(n) => {
            let text = number(tracker, n);
            (text.clone(), text)
        }
        TrackedValue::Scale(point) => (
            format!("{}/5", point.get()),
            format!("{} of 5", point.get()),
        ),
        TrackedValue::YesNo(yes) => {
            let text = if yes { "yes" } else { "no" };
            (text.to_owned(), text.to_owned())
        }
    }
}

/// A Number Tracker's number at its own decimal places, with its unit:
/// "7.0 h" for 7 at one place. Other kinds' averages at one place.
fn number(tracker: &Tracker, n: Decimal) -> String {
    match tracker.kind() {
        TrackerKind::Number { unit, decimals } => {
            let text = fixed(n, decimals.get());
            if unit.as_str().is_empty() {
                text
            } else {
                format!("{text} {}", unit.as_str())
            }
        }
        TrackerKind::Scale | TrackerKind::YesNo => fixed(n, 1),
    }
}

/// `n` written with exactly `places` decimal places, or as it is when it
/// has more.
fn fixed(n: Decimal, places: u8) -> String {
    if n.places() > places {
        return n.to_string();
    }
    let sign = if n.hundredths() < 0 { "-" } else { "" };
    let (whole, cents) = (n.hundredths().abs() / 100, n.hundredths().abs() % 100);
    match places {
        0 => format!("{sign}{whole}"),
        1 => format!("{sign}{whole}.{}", cents / 10),
        _ => format!("{sign}{whole}.{cents:02}"),
    }
}

/// A period's summary of a Tracker: pieces of text, each strong or weak,
/// and what a screen reader says.
#[derive(Debug, PartialEq, Eq)]
pub struct SummaryText {
    pub pieces: Vec<(String, bool)>,
    pub name: String,
}

/// "7.2 h avg · 3 days", "3.7 of 5 avg · 3 days", "yes on 2 of 3 days", or
/// "no values", the figure strong.
pub fn summary_text(tracker: &Tracker, summary: &TrackerSummary) -> SummaryText {
    let days = summary.days_recorded;
    let days_text = if days == 1 {
        "1 day".to_owned()
    } else {
        format!("{days} days")
    };
    let weak = |text: String| (text, false);
    let strong = |text: String| (text, true);
    match summary.tally {
        TrackerTally::YesDays(yes) if days > 0 => SummaryText {
            pieces: vec![
                weak("yes on ".to_owned()),
                strong(yes.to_string()),
                weak(format!(" of {days_text}")),
            ],
            name: format!("yes on {yes} of {days_text}"),
        },
        TrackerTally::Average(Some(average)) if days > 0 => {
            let figure = number(tracker, average);
            let of = match tracker.kind() {
                TrackerKind::Scale => " of 5",
                TrackerKind::Number { .. } | TrackerKind::YesNo => "",
            };
            SummaryText {
                pieces: vec![
                    strong(figure.clone()),
                    weak(format!("{of} avg · {days_text}")),
                ],
                name: format!("average {figure}{of} over {days_text}"),
            }
        }
        TrackerTally::YesDays(_) | TrackerTally::Average(_) => SummaryText {
            pieces: vec![weak("no values".to_owned())],
            name: "no values".to_owned(),
        },
    }
}

/// The Tracker's name, weak once archived, and its summary at the right
/// end, on a row `height` tall. Read as "Sleep: average 7.2 h over 3 days", with ", archived" after
/// the name of an archived Tracker.
pub fn summary_row(ui: &mut Ui, tracker: &Tracker, summary: &TrackerSummary, height: f32) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let text = summary_text(tracker, summary);
    let visuals = ui.visuals();
    let mut job = LayoutJob::default();
    for (piece, strong) in &text.pieces {
        let (size, color) = if *strong {
            (NAME_SIZE, visuals.strong_text_color())
        } else {
            (NOTE_SIZE, visuals.weak_text_color())
        };
        job.append(
            piece,
            0.0,
            TextFormat::simple(FontId::proportional(size), color),
        );
    }
    let summary_galley = ui.painter().layout_job(job);
    let name = tracker.name().as_str();
    // An archived Tracker's name is weak, with "archived" after it.
    let mut name_job = LayoutJob {
        wrap: TextWrapping {
            max_width: rect.width() - summary_galley.size().x - NAME_GAP,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('…'),
        },
        ..LayoutJob::default()
    };
    let name_color = if tracker.archived() {
        visuals.weak_text_color()
    } else {
        visuals.text_color()
    };
    name_job.append(
        name,
        0.0,
        TextFormat::simple(FontId::proportional(NAME_SIZE), name_color),
    );
    if tracker.archived() {
        let format = TextFormat {
            font_id: FontId::proportional(NOTE_SIZE),
            color: visuals.weak_text_color(),
            italics: true,
            ..TextFormat::default()
        };
        name_job.append("archived", ARCHIVED_GAP, format);
    }
    let name_galley = ui.painter().layout_job(name_job);
    let archived = if tracker.archived() { ", archived" } else { "" };
    let label = format!("{name}{archived}: {}", text.name);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &label));
    let painter = ui.painter();
    let top = |height: f32| rect.center().y - height / 2.0;
    painter.galley(
        pos2(rect.left(), top(name_galley.size().y)),
        name_galley,
        Color32::PLACEHOLDER,
    );
    painter.galley(
        pos2(
            rect.right() - summary_galley.size().x,
            top(summary_galley.size().y),
        ),
        summary_galley,
        Color32::PLACEHOLDER,
    );
}

/// One month of a year's bar row.
#[derive(Debug, Clone, PartialEq)]
pub enum Bar {
    /// No value that month: a faint gap, never a bar of 0.
    Empty,
    /// `share` of the row's height, from 0 to 1, and the month's average as
    /// a screen reader says it.
    Filled { share: f32, text: String },
}

/// The twelve months as bars. A Scale fills toward 5 and a Yes/No toward
/// every day yes. A Number fills toward its largest month, from 0, or from
/// its smallest month when that is below 0.
pub fn month_bars(tracker: &Tracker, months: &[Option<Decimal>; 12]) -> [Bar; 12] {
    let recorded = months.iter().flatten().map(|m| m.hundredths());
    let (low, high) = match tracker.kind() {
        TrackerKind::Number { .. } => (
            recorded.clone().min().unwrap_or(0).min(0),
            recorded.max().unwrap_or(0).max(0),
        ),
        TrackerKind::Scale => (0, 500),
        TrackerKind::YesNo => (0, 100),
    };
    months.map(|month| match month {
        None => Bar::Empty,
        Some(average) => {
            let span = (high - low) as f32;
            let share = if span > 0.0 {
                ((average.hundredths() - low) as f32 / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let text = match tracker.kind() {
                TrackerKind::YesNo => format!("{}% yes", average.hundredths()),
                TrackerKind::Scale => format!("{} of 5", number(tracker, average)),
                TrackerKind::Number { .. } => number(tracker, average),
            };
            Bar::Filled { share, text }
        }
    })
}

/// The twelve months as bars in the Tracker's kind color, faded once it
/// is archived. Read as "Sleep by month: Jan 7.2 h, Feb no values, …".
pub fn month_bars_ui(ui: &mut Ui, tracker: &Tracker, months: &[Option<Decimal>; 12]) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), BARS_HEIGHT), Sense::hover());
    let bars = month_bars(tracker, months);
    let label = {
        let months = bars.iter().zip(MONTHS).map(|(bar, month)| match bar {
            Bar::Empty => format!("{month} no values"),
            Bar::Filled { text, .. } => format!("{month} {text}"),
        });
        format!(
            "{} by month: {}",
            tracker.name().as_str(),
            months.collect::<Vec<_>>().join(", ")
        )
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &label));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut color = kind_color(tracker.kind());
    if tracker.archived() {
        color = color.gamma_multiply(ARCHIVED_STRENGTH);
    }
    let faint = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let painter = ui.painter();
    for (i, bar) in bars.iter().enumerate() {
        let slot = slot(rect, i);
        match bar {
            Bar::Empty => {
                let mark =
                    Rect::from_min_max(pos2(slot.left(), slot.bottom() - GAP_MARK), slot.max);
                painter.rect_filled(mark, 0.0, faint);
            }
            Bar::Filled { share, .. } => {
                let height = (share * slot.height()).max(MIN_BAR);
                let bar = Rect::from_min_max(pos2(slot.left(), slot.bottom() - height), slot.max);
                painter.rect_filled(bar, 1.5, color);
            }
        }
    }
}

/// The months' initials under the bars, J to D, once under the last row.
pub fn month_initials(ui: &mut Ui) {
    let font = FontId::proportional(INITIALS_SIZE);
    let height = ui.fonts_mut(|f| f.row_height(&font));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let color = ui.visuals().weak_text_color();
    for (i, month) in MONTHS.iter().enumerate() {
        let initial = &month[..1];
        ui.painter().text(
            pos2(slot(rect, i).center().x, rect.top()),
            Align2::CENTER_TOP,
            initial,
            font.clone(),
            color,
        );
    }
}

/// Month `i`'s share of `row`'s width.
fn slot(row: Rect, i: usize) -> Rect {
    let width = (row.width() - BAR_GAP * 11.0) / 12.0;
    let left = row.left() + i as f32 * (width + BAR_GAP);
    Rect::from_min_size(pos2(left, row.top()), vec2(width, row.height()))
}

const VALUE_GAP: f32 = 12.0;
const NAME_VALUE_GAP: f32 = 4.0;

/// A Tracker's name, weak, and its value as a day's row shows them.
fn value_galleys(ui: &Ui, tracker: &Tracker, value: TrackedValue) -> [Arc<Galley>; 2] {
    let font = FontId::proportional(NOTE_SIZE);
    let visuals = ui.visuals();
    let painter = ui.painter();
    [
        painter.layout_no_wrap(
            tracker.name().as_str().to_owned(),
            font.clone(),
            visuals.weak_text_color(),
        ),
        painter.layout_no_wrap(value_text(tracker, value).0, font, visuals.text_color()),
    ]
}

/// Where each Tracker's value sits on every day's row of a week, so a
/// Tracker's values line up from day to day: one column per Tracker with a
/// value that week, as wide as its widest name and value. The columns that
/// do not fit are cut, and "…" stands in their place.
#[derive(Default)]
pub struct ValueColumns {
    columns: Vec<(TrackerId, f32)>,
    /// The width of "…" when some columns are cut.
    cut: Option<f32>,
}

impl ValueColumns {
    /// The columns of `order`'s Trackers that have a value in `days`, in
    /// that order, as many as fit in `width`.
    pub fn fit(
        ui: &Ui,
        order: impl Iterator<Item = TrackerId>,
        days: &[Vec<(&Tracker, TrackedValue)>],
        width: f32,
    ) -> Self {
        let mut columns: Vec<(TrackerId, f32)> = order
            .filter_map(|id| {
                let widths = days
                    .iter()
                    .flatten()
                    .filter(|(t, _)| t.id() == id)
                    .map(|(t, v)| {
                        let [name, value] = value_galleys(ui, t, *v);
                        name.size().x + NAME_VALUE_GAP + value.size().x
                    });
                Some((id, widths.reduce(f32::max)?))
            })
            .collect();
        let mut fitted = ValueColumns {
            columns: Vec::new(),
            cut: None,
        };
        if span(&columns) <= width {
            fitted.columns = columns;
            return fitted;
        }
        let more = ellipsis(ui).size().x;
        while !columns.is_empty() && span(&columns) + VALUE_GAP + more > width {
            columns.pop();
        }
        fitted.columns = columns;
        fitted.cut = Some(more);
        fitted
    }

    fn width(&self) -> f32 {
        let more = self.cut.map_or(0.0, |more| {
            let gap = if self.columns.is_empty() {
                0.0
            } else {
                VALUE_GAP
            };
            gap + more
        });
        span(&self.columns) + more
    }
}

/// The width of `columns` side by side.
fn span(columns: &[(TrackerId, f32)]) -> f32 {
    let gaps = columns.len().saturating_sub(1) as f32 * VALUE_GAP;
    columns.iter().map(|(_, w)| w).sum::<f32>() + gaps
}

fn ellipsis(ui: &Ui) -> Arc<Galley> {
    ui.painter().layout_no_wrap(
        "…".to_owned(),
        FontId::proportional(NOTE_SIZE),
        ui.visuals().weak_text_color(),
    )
}

/// Paints a day's values in `columns` at the right end of `line`, each
/// Tracker's name weak and its value after it. Returns where they are,
/// what a screen reader hears, which is every value, and whether some
/// columns are cut.
pub fn paint_values(
    ui: &Ui,
    line: Rect,
    values: &[(&Tracker, TrackedValue)],
    columns: &ValueColumns,
) -> (Rect, String, bool) {
    let names = values
        .iter()
        .map(|(tracker, value)| {
            let name = tracker.name().as_str();
            format!("{name} {}", value_text(tracker, *value).1)
        })
        .collect::<Vec<_>>()
        .join(", ");
    let painter = ui.painter();
    let top = |height: f32| line.center().y - height / 2.0;
    let mut left = line.right() - columns.width();
    let rect = Rect::from_min_max(pos2(left, line.top()), line.max);
    for (id, column) in &columns.columns {
        if let Some((tracker, value)) = values.iter().find(|(t, _)| t.id() == *id) {
            let [name, value] = value_galleys(ui, tracker, *value);
            let value_left = left + name.size().x + NAME_VALUE_GAP;
            painter.galley(pos2(left, top(name.size().y)), name, Color32::PLACEHOLDER);
            painter.galley(
                pos2(value_left, top(value.size().y)),
                value,
                Color32::PLACEHOLDER,
            );
        }
        left += column + VALUE_GAP;
    }
    if columns.cut.is_some() {
        let more = ellipsis(ui);
        let left = line.right() - more.size().x;
        painter.galley(pos2(left, top(more.size().y)), more, Color32::PLACEHOLDER);
    }
    (rect, names, columns.cut.is_some())
}

#[cfg(test)]
mod tests {
    use domain::{Decimals, ScaleValue, TrackerName, Unit};

    use super::*;

    fn tracker(kind: TrackerKind) -> Tracker {
        Tracker::restore(
            TrackerId::new(),
            TrackerName::parse("Sleep").unwrap(),
            kind,
            Some(0),
            1,
        )
    }

    fn sleep() -> Tracker {
        tracker(TrackerKind::Number {
            unit: Unit::parse("h").unwrap(),
            decimals: Decimals::new(1).unwrap(),
        })
    }

    fn dec(raw: &str) -> Decimal {
        Decimal::parse(raw).unwrap()
    }

    fn summary(t: &Tracker, days: u32, tally: TrackerTally) -> TrackerSummary {
        TrackerSummary {
            tracker: t.id(),
            days_recorded: days,
            tally,
        }
    }

    #[test]
    fn a_value_shows_at_its_trackers_places_with_its_unit() {
        let sleep = sleep();
        assert_eq!(
            value_text(&sleep, TrackedValue::Number(dec("8"))).0,
            "8.0 h"
        );
        let energy = tracker(TrackerKind::Scale);
        let four = TrackedValue::Scale(ScaleValue::new(4).unwrap());
        assert_eq!(
            value_text(&energy, four),
            ("4/5".to_owned(), "4 of 5".to_owned())
        );
        let ran = tracker(TrackerKind::YesNo);
        assert_eq!(value_text(&ran, TrackedValue::YesNo(false)).0, "no");
    }

    #[test]
    fn a_summary_says_the_average_or_the_yes_days_and_the_days_recorded() {
        let sleep = sleep();
        let text = summary_text(
            &sleep,
            &summary(&sleep, 3, TrackerTally::Average(Some(dec("7.2")))),
        );
        assert_eq!(text.name, "average 7.2 h over 3 days");
        let energy = tracker(TrackerKind::Scale);
        let text = summary_text(
            &energy,
            &summary(&energy, 1, TrackerTally::Average(Some(dec("4")))),
        );
        assert_eq!(text.name, "average 4.0 of 5 over 1 day");
        let ran = tracker(TrackerKind::YesNo);
        let text = summary_text(&ran, &summary(&ran, 3, TrackerTally::YesDays(2)));
        assert_eq!(text.name, "yes on 2 of 3 days");
        let text = summary_text(&ran, &summary(&ran, 0, TrackerTally::YesDays(0)));
        assert_eq!(text.name, "no values");
    }

    #[test]
    fn a_month_with_no_value_is_a_gap_and_a_month_of_zero_is_a_bar() {
        let sleep = sleep();
        let mut months = [None; 12];
        months[0] = Some(dec("8"));
        months[2] = Some(dec("4"));
        months[3] = Some(dec("0"));
        let bars = month_bars(&sleep, &months);
        assert_eq!(bars[1], Bar::Empty);
        assert_eq!(
            bars[0],
            Bar::Filled {
                share: 1.0,
                text: "8.0 h".to_owned()
            }
        );
        assert!(matches!(bars[2], Bar::Filled { share, .. } if share == 0.5));
        assert!(matches!(bars[3], Bar::Filled { share, .. } if share == 0.0));
    }

    #[test]
    fn a_yes_no_month_fills_by_its_share_of_yes_days() {
        let ran = tracker(TrackerKind::YesNo);
        let mut months = [None; 12];
        months[5] = Some(dec("0.67"));
        let bars = month_bars(&ran, &months);
        assert!(
            matches!(&bars[5], Bar::Filled { share, text } if (*share - 0.67).abs() < 1e-6 && text == "67% yes")
        );
        assert!(bars[..5].iter().all(|b| *b == Bar::Empty));
    }

    #[test]
    fn the_columns_that_do_not_fit_are_cut_from_the_end() {
        let sleep = sleep();
        let ran = tracker(TrackerKind::YesNo);
        let unrecorded = tracker(TrackerKind::Scale);
        let days = vec![
            vec![(&sleep, TrackedValue::Number(dec("7.5")))],
            vec![
                (&sleep, TrackedValue::Number(dec("10"))),
                (&ran, TrackedValue::YesNo(true)),
            ],
        ];
        let order = || [sleep.id(), unrecorded.id(), ran.id()].into_iter();
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let all = ValueColumns::fit(ui, order(), &days, f32::INFINITY);
            let ids: Vec<TrackerId> = all.columns.iter().map(|(id, _)| *id).collect();
            assert_eq!(
                ids,
                [sleep.id(), ran.id()],
                "a Tracker with no value has no column"
            );
            assert!(all.cut.is_none());
            let one = ValueColumns::fit(ui, order(), &days, all.width() - 1.0);
            assert_eq!(one.columns.len(), 1);
            assert_eq!(
                one.columns[0], all.columns[0],
                "Sleep's column is its widest value's"
            );
            assert!(one.cut.is_some());
        });
        output.textures_delta.clear();
    }
}
