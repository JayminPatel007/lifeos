//! Small widgets that paint themselves, shared by the zones. Each costs a
//! fraction of its egui counterpart a frame, which matters on long lists.

use egui::accesskit::Role;
use egui::{
    Align2, Color32, FontId, Response, RichText, Sense, Stroke, StrokeKind, TextStyle,
    TextWrapMode, Ui, Vec2, WidgetInfo, WidgetText, vec2,
};

/// Softer than egui's pure red, and readable on both themes.
pub const ERROR_COLOR: Color32 = Color32::from_rgb(235, 87, 80);
pub const PILL_SIZE: Vec2 = vec2(76.0, 20.0);

/// A row's title in `width`, elided with "…" when it does not fit, with the
/// full title on hover. It lays out like `Label::truncate` but paints itself,
/// because a `Label` needs a nested layout to sit left of the row's controls.
/// `role` is what a screen reader calls it, such as a heading.
pub fn title_label(ui: &mut Ui, text: RichText, width: f32, role: Role) {
    let width = width.max(0.0);
    let galley = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        width,
        TextStyle::Body,
    );
    let (rect, response) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(role, true, galley.text()));
    if ui.is_rect_visible(rect) {
        let response = if galley.elided {
            response.on_hover_text(galley.text())
        } else {
            response
        };
        ui.painter()
            .galley(response.rect.left_top(), galley, ui.visuals().text_color());
    }
}

/// A weak text button that shows its frame only under the pointer or focus,
/// so a list of rows reads as its items first and controls second. It paints
/// itself, like `pill`, because `egui::Button` costs about 1.4 µs a frame
/// and every visible row has two. `name` is what a screen reader says.
pub fn row_button(ui: &mut Ui, text: &str, name: impl Fn() -> String) -> Response {
    let font = TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    let size = galley.size() + 2.0 * ui.spacing().button_padding;
    let size = vec2(size.x, size.y.max(ui.spacing().interact_size.y));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name()));
    if ui.is_rect_visible(rect) {
        let color = if response.hovered() || response.has_focus() {
            let visuals = ui.style().interact(&response);
            ui.painter().rect(
                rect,
                visuals.corner_radius,
                visuals.weak_bg_fill,
                visuals.bg_stroke,
                StrokeKind::Inside,
            );
            visuals.text_color()
        } else {
            ui.visuals().weak_text_color()
        };
        let top_left = rect.center() - galley.size() / 2.0;
        ui.painter().galley(top_left, galley, color);
    }
    response
}

pub fn pending_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).weak().italics());
}

pub enum PillStyle {
    Filled,
    Outlined,
}

/// A small fixed-size tag such as a priority chip. It reads as a label to
/// accessibility tools.
pub fn pill(ui: &mut Ui, text: &str, color: Color32, style: PillStyle) {
    let (rect, response) = ui.allocate_exact_size(PILL_SIZE, Sense::hover());
    let painter = ui.painter();
    let (fill, stroke) = match style {
        PillStyle::Filled => (color.gamma_multiply(0.18), Stroke::NONE),
        PillStyle::Outlined => (Color32::TRANSPARENT, Stroke::new(1.0, color)),
    };
    painter.rect(rect, 5.0, fill, stroke, StrokeKind::Inside);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(12.0),
        color,
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
}
