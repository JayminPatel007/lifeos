//! The top bar that switches between the zones.

use egui::accesskit::Role;
use egui::{Align2, Color32, FontId, Sense, Stroke, Ui, WidgetInfo, vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Focus,
    Alignment,
    Cycles,
    Knowledge,
}

impl Zone {
    /// In the order the tabs show.
    const ALL: [Zone; 4] = [Zone::Focus, Zone::Alignment, Zone::Cycles, Zone::Knowledge];

    fn label(self) -> &'static str {
        match self {
            Zone::Focus => "Focus Zone",
            Zone::Alignment => "Alignment Zone",
            Zone::Cycles => "Cycles",
            Zone::Knowledge => "Knowledge",
        }
    }
}

const TAB_HEIGHT: f32 = 34.0;
const TAB_PADDING: f32 = 12.0;
/// The thickness of the line under the selected tab.
const UNDERLINE: f32 = 2.0;

/// One tab per zone, left to right. A click on a tab makes its zone `current`.
pub fn tabs(ui: &mut Ui, current: &mut Zone) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        // Every tab in this frame shows the zone the frame started on.
        let shown = *current;
        for zone in Zone::ALL {
            if tab(ui, zone.label(), shown == zone) {
                *current = zone;
            }
        }
    });
}

/// A tab that a screen reader reads as a tab with its selected state.
/// Returns whether it was clicked.
fn tab(ui: &mut Ui, text: &str, selected: bool) -> bool {
    let font = FontId::proportional(15.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    let size = vec2(galley.size().x + 2.0 * TAB_PADDING, TAB_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Tab, true, text));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_selected(selected));
    let visuals = ui.visuals();
    let color = if selected {
        visuals.strong_text_color()
    } else if response.hovered() || response.has_focus() {
        visuals.text_color()
    } else {
        visuals.weak_text_color()
    };
    let painter = ui.painter();
    painter.galley(
        Align2::CENTER_CENTER
            .anchor_size(rect.center(), galley.size())
            .min,
        galley,
        color,
    );
    if selected {
        let y = rect.bottom() - UNDERLINE / 2.0;
        let x = rect.x_range().shrink(TAB_PADDING / 2.0);
        painter.hline(x, y, Stroke::new(UNDERLINE, visuals.selection.bg_fill));
    }
    response.clicked()
}
