//! Topics where an item shows them: small chips on a row, which open the
//! **Topics…** menu that sets them, and the chips a form picks Topics with.

use std::collections::BTreeSet;
use std::sync::Arc;

use domain::{NotableItem, Topic, TopicId, TopicSet};
use egui::accesskit::Role;
use egui::{
    Checkbox, Color32, FontId, Galley, Popup, Pos2, Rect, Sense, Stroke, StrokeKind, TextStyle, Ui,
    Vec2, WidgetInfo, vec2,
};

use crate::notables::{NotableAsk, Notables};

/// The height of a chip in a form, which a form's labels line up with.
pub const PICKER_CHIP_HEIGHT: f32 = 22.0;
const ROW_CHIP_HEIGHT: f32 = 18.0;
const ROW_CHIP_PADDING: f32 = 7.0;
const ROW_CHIP_GAP: f32 = 4.0;
const MENU_MIN_WIDTH: f32 = 160.0;
const TOPICS: &str = "Topics…";

/// What a row's **Topics…** control shows and sets.
pub struct RowTopics<'a> {
    /// Every Topic, by title, for the menu.
    pub all: &'a [Topic],
    /// The Topics the row's item links to.
    pub set: &'a TopicSet,
    /// The item's title, which names the control for a screen reader.
    pub title: &'a str,
    /// What the cap's tooltip calls the item, such as "An Action".
    pub noun: &'a str,
    /// The widest the chips get. A chip that does not fit folds into "+n".
    pub max_width: f32,
    /// False while the item is changing, when the chips only show.
    pub enabled: bool,
    /// The item's Notable, marked and unmarked from the end of the menu,
    /// if the row offers it there.
    pub notable: Option<(&'a Notables, NotableItem)>,
}

/// What the user chose in a row's Topics… menu.
pub enum TopicsAsk {
    Set(TopicSet),
    Notable(NotableAsk),
}

/// The item's Topics as chips, or **Topics…** when it has none. Either
/// opens a menu of every Topic to check, five at most, then the item's
/// Notable entry, if the row offers one. Nothing shows while the menu
/// would be empty, nor on a disabled row with no Topics. A screen reader
/// hears a button named "Choose Topics for <title>" whose value names the
/// Topics. Returns what the user chose. Only a row whose menu is open pays
/// for the menu.
pub fn row_topics(ui: &mut Ui, row: RowTopics<'_>) -> Option<TopicsAsk> {
    if (row.all.is_empty() && row.notable.is_none()) || (!row.enabled && row.set.is_empty()) {
        return None;
    }
    let shown = match layout_chips(ui, row.all, row.set, row.max_width) {
        Some(chips) => Shown::Chips(chips),
        None => Shown::Button(button_galley(ui)),
    };
    let size = match &shown {
        Shown::Chips(chips) => chips.size,
        Shown::Button(galley) => galley.size() + 2.0 * ui.spacing().button_padding,
    };
    let size = vec2(size.x, size.y.max(ui.spacing().interact_size.y));
    let sense = if row.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(
            Role::Button,
            row.enabled,
            format!("Choose Topics for {}", row.title),
        );
        if let Shown::Chips(chips) = &shown {
            info.current_text_value = Some(chips.names.clone());
        }
        info
    });
    if ui.is_rect_visible(rect) {
        let hot = row.enabled && (response.hovered() || response.has_focus());
        if hot {
            let visuals = ui.style().interact(&response);
            ui.painter().rect(
                rect,
                visuals.corner_radius,
                visuals.weak_bg_fill,
                visuals.bg_stroke,
                StrokeKind::Inside,
            );
        }
        match shown {
            Shown::Chips(chips) => chips.paint(ui, rect),
            Shown::Button(galley) => {
                let color = if hot {
                    ui.visuals().text_color()
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.painter()
                    .galley(rect.center() - galley.size() / 2.0, galley, color);
            }
        }
    }
    if !row.enabled
        || (!response.clicked()
            && !Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response)))
    {
        return None;
    }
    let mut chosen = None;
    Popup::menu(&response).show(|ui| {
        ui.set_min_width(MENU_MIN_WIDTH);
        let full = row.set.iter().len() >= TopicSet::MAX;
        for topic in row.all {
            let mut on = row.set.contains(topic.id());
            let enabled = on || !full;
            let checkbox = ui.add_enabled(enabled, Checkbox::new(&mut on, topic.title().as_str()));
            let checkbox = checkbox
                .on_disabled_hover_text(format!("{} links to five Topics at most.", row.noun));
            if checkbox.clicked() {
                chosen = Some(TopicsAsk::Set(toggled(row.set, topic.id())));
            }
        }
        if let Some((notables, item)) = row.notable {
            if !row.all.is_empty() {
                ui.separator();
            }
            if let Some(ask) = notables.menu_entry(ui, item, row.title, response.rect) {
                chosen = Some(TopicsAsk::Notable(ask));
            }
        }
    });
    chosen
}

/// `set` with `id` added, or taken away if it was there. A full set stays
/// as it is, since the menu disables what would overfill it.
fn toggled(set: &TopicSet, id: TopicId) -> TopicSet {
    let mut ids: BTreeSet<TopicId> = set.iter().collect();
    if !ids.remove(&id) {
        ids.insert(id);
    }
    TopicSet::new(ids).unwrap_or_else(|_| set.clone())
}

fn button_galley(ui: &Ui) -> Arc<Galley> {
    let font = TextStyle::Button.resolve(ui.style());
    ui.painter()
        .layout_no_wrap(TOPICS.to_owned(), font, Color32::PLACEHOLDER)
}

/// What a row's Topics control shows: the chips, or the **Topics…** text.
enum Shown {
    Chips(Chips),
    Button(Arc<Galley>),
}

/// The chips a row shows, laid out but not painted.
struct Chips {
    galleys: Vec<Arc<Galley>>,
    size: Vec2,
    /// "Running, Strength", for a screen reader.
    names: String,
}

/// The Topics of `all` in `set`, by title, as chips that only show, such
/// as on a Person's page. A screen reader hears a label that names them.
pub fn topic_chips(ui: &mut Ui, all: &[Topic], set: &TopicSet, max_width: f32) {
    let Some(chips) = layout_chips(ui, all, set, max_width) else {
        return;
    };
    let (rect, response) = ui.allocate_exact_size(chips.size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &chips.names));
    if ui.is_rect_visible(rect) {
        chips.paint(ui, rect);
    }
}

/// The Topics of `all` in `set`, by title, as far as they fit in
/// `max_width`, then "+n" for the rest. `None` when `set` is empty.
fn layout_chips(ui: &Ui, all: &[Topic], set: &TopicSet, max_width: f32) -> Option<Chips> {
    if set.is_empty() {
        return None;
    }
    let font = FontId::proportional(12.0);
    let layout = |text: String| {
        ui.painter()
            .layout_no_wrap(text, font.clone(), Color32::PLACEHOLDER)
    };
    // `all` is by title, so its positions put the chips in title order.
    let mut at: Vec<usize> = set
        .iter()
        .filter_map(|id| all.iter().position(|t| t.id() == id))
        .collect();
    if at.is_empty() {
        // Topics the list does not hold yet, such as one made on another client.
        return None;
    }
    at.sort_unstable();
    let titles: Vec<&str> = at.iter().map(|&i| all[i].title().as_str()).collect();
    let chip_width = |galley: &Galley| galley.size().x + 2.0 * ROW_CHIP_PADDING;
    let mut galleys = Vec::with_capacity(titles.len());
    let mut width = -ROW_CHIP_GAP;
    for (i, title) in titles.iter().enumerate() {
        let galley = layout((*title).to_owned());
        let rest = titles.len() - i - 1;
        let more = if rest > 0 {
            ROW_CHIP_GAP + chip_width(&layout(format!("+{rest}")))
        } else {
            0.0
        };
        let next = width + ROW_CHIP_GAP + chip_width(&galley);
        if i > 0 && next + more > max_width {
            galleys.push(layout(format!("+{}", titles.len() - i)));
            width += ROW_CHIP_GAP + chip_width(galleys.last().unwrap());
            break;
        }
        width = next;
        galleys.push(galley);
    }
    Some(Chips {
        galleys,
        size: vec2(width.min(max_width), ROW_CHIP_HEIGHT),
        names: titles.join(", "),
    })
}

impl Chips {
    /// Left to right in `rect`, each chip a soft pill in the selection's
    /// color. A chip too long for the row is cut at the row's end.
    fn paint(self, ui: &Ui, rect: Rect) {
        let visuals = ui.visuals();
        let fill = visuals.selection.bg_fill.gamma_multiply(0.35);
        let text = visuals.text_color();
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let mut left = rect.left();
        let top = rect.center().y - ROW_CHIP_HEIGHT / 2.0;
        for galley in self.galleys {
            let width = galley.size().x + 2.0 * ROW_CHIP_PADDING;
            let chip = Rect::from_min_size(Pos2::new(left, top), vec2(width, ROW_CHIP_HEIGHT));
            painter.rect_filled(chip, ROW_CHIP_HEIGHT / 2.0, fill);
            painter.galley(chip.center() - galley.size() / 2.0, galley, text);
            left += width + ROW_CHIP_GAP;
        }
    }
}

/// One chip per Topic to link, wrapped, each a checkbox named "Topic
/// <title>". Once five are chosen the rest are disabled, with a tooltip
/// that says `noun` links to five at most, such as "A Person".
pub fn topic_picker(ui: &mut Ui, all: &[Topic], chosen: &mut BTreeSet<TopicId>, noun: &str) {
    if all.is_empty() {
        ui.label(egui::RichText::new("No Topics yet. Add them under Topics.").weak());
        return;
    }
    let full = chosen.len() >= TopicSet::MAX;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for topic in all {
            let on = chosen.contains(&topic.id());
            if picker_chip(ui, topic.title().as_str(), on, on || !full, noun) {
                if on {
                    chosen.remove(&topic.id());
                } else {
                    chosen.insert(topic.id());
                }
            }
        }
    });
}

/// A Topic to link, as a checkbox named "Topic <title>". Returns whether it
/// was clicked.
fn picker_chip(ui: &mut Ui, title: &str, on: bool, enabled: bool, noun: &str) -> bool {
    let font = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), font, Color32::PLACEHOLDER);
    let size = vec2(galley.size().x + 20.0, PICKER_CHIP_HEIGHT);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| {
        WidgetInfo::selected(Role::CheckBox, enabled, on, format!("Topic {title}"))
    });
    let visuals = ui.visuals();
    let hot = enabled && (response.hovered() || response.has_focus());
    let accent = visuals.selection.bg_fill;
    let (fill, stroke, text) = if on {
        (
            accent.gamma_multiply(0.45),
            Stroke::new(1.0, accent),
            visuals.strong_text_color(),
        )
    } else if hot {
        (
            visuals.widgets.hovered.weak_bg_fill,
            visuals.widgets.hovered.bg_stroke,
            visuals.text_color(),
        )
    } else {
        let text = if enabled {
            visuals.text_color()
        } else {
            visuals.weak_text_color().gamma_multiply(0.6)
        };
        (
            Color32::TRANSPARENT,
            visuals.widgets.noninteractive.bg_stroke,
            text,
        )
    };
    ui.painter().rect(
        rect,
        PICKER_CHIP_HEIGHT / 2.0,
        fill,
        stroke,
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, text);
    let response = if enabled {
        response
    } else {
        response.on_hover_text(format!("{noun} links to five Topics at most."))
    };
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_adds_a_missing_topic_and_takes_away_a_present_one() {
        let (a, b) = (TopicId::new(), TopicId::new());
        let set = TopicSet::new([a]).unwrap();
        assert_eq!(toggled(&set, b), TopicSet::new([a, b]).unwrap());
        assert_eq!(toggled(&set, a), TopicSet::empty());
    }

    #[test]
    fn toggling_a_sixth_topic_keeps_the_full_set() {
        let ids: Vec<TopicId> = (0..TopicSet::MAX).map(|_| TopicId::new()).collect();
        let full = TopicSet::new(ids).unwrap();
        assert_eq!(toggled(&full, TopicId::new()), full);
    }
}
