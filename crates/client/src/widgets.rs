//! Small widgets that paint themselves, shared by the zones. Each costs a
//! fraction of its egui counterpart a frame, which matters on long lists.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, CursorIcon, FontId, FontSelection, Galley, Id, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextStyle, TextWrapMode, Ui, Vec2, WidgetInfo, WidgetText,
    vec2,
};

/// Softer than egui's pure red, and readable on both themes.
pub const ERROR_COLOR: Color32 = Color32::from_rgb(235, 87, 80);
pub const PILL_SIZE: Vec2 = vec2(76.0, 20.0);
/// The size of the weak note after a title.
const NOTE_SIZE: f32 = 13.0;
/// The space between a title and its note.
const NOTE_GAP: f32 = 10.0;
/// Fits "Topics" beside a form's fields.
const FORM_LABEL_WIDTH: f32 = 52.0;

/// A row's title in `width`, elided with "…" when it does not fit, with the
/// full title on hover. It lays out like `Label::truncate` but paints itself,
/// because a `Label` needs a nested layout to sit left of the row's controls.
/// `role` is what a screen reader calls it, such as a heading.
pub fn title_label(ui: &mut Ui, text: RichText, width: f32, role: Role) {
    text_in_width(ui, text.into(), width, role, str::to_owned);
}

/// Like `title_label`, with `note`, such as the name of the row's Project,
/// after the title in smaller weak text. The two are elided as one. A
/// screen reader hears "<title>, <note>".
pub fn title_with_note(ui: &mut Ui, title: RichText, note: &str, width: f32, role: Role) {
    let mut job = LayoutJob::default();
    title.append_to(&mut job, ui.style(), FontSelection::Default, Align::Center);
    let title_end = job.text.len();
    let format = TextFormat {
        font_id: FontId::proportional(NOTE_SIZE),
        color: ui.visuals().weak_text_color(),
        valign: Align::Center,
        ..TextFormat::default()
    };
    job.append(note, NOTE_GAP, format);
    text_in_width(ui, job.into(), width, role, |text| {
        format!("{}, {}", &text[..title_end], &text[title_end..])
    });
}

/// `text` on one line at its own width, read as `role`, such as a
/// section's heading.
pub fn fitted_label(ui: &mut Ui, text: RichText, role: Role) {
    let galley = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(role, true, galley.text()));
    if ui.is_rect_visible(rect) {
        ui.painter()
            .galley(rect.min, galley, ui.visuals().text_color());
    }
}

/// Paints `text` on one line in `width`, elided when it does not fit, and
/// names it `name(<laid out text>)` for screen readers and the hover text.
fn text_in_width(
    ui: &mut Ui,
    text: WidgetText,
    width: f32,
    role: Role,
    name: impl Fn(&str) -> String,
) {
    let width = width.max(0.0);
    let galley = text.into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(role, true, name(galley.text())));
    if ui.is_rect_visible(rect) {
        let response = if galley.elided {
            response.on_hover_text(name(galley.text()))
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
    let galley = row_button_galley(ui, text);
    let size = row_button_size(ui, galley.size());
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

/// The space a `row_button` showing `text` takes, left empty, so the
/// controls after it line up with the rows that show the button.
pub fn row_button_space(ui: &mut Ui, text: &str) {
    let size = row_button_size(ui, row_button_galley(ui, text).size());
    ui.allocate_exact_size(size, Sense::hover());
}

fn row_button_galley(ui: &Ui, text: &str) -> Arc<Galley> {
    let font = TextStyle::Button.resolve(ui.style());
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
}

fn row_button_size(ui: &Ui, text: Vec2) -> Vec2 {
    let size = text + 2.0 * ui.spacing().button_padding;
    vec2(size.x, size.y.max(ui.spacing().interact_size.y))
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

/// "‹ <to>" in weak text with no padding, so it lines up with the heading
/// under it. A screen reader hears "Back to <to>".
pub fn back_link(ui: &mut Ui, to: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(
        format!("‹ {to}"),
        TextStyle::Button.resolve(ui.style()),
        Color32::PLACEHOLDER,
    );
    let size = vec2(galley.size().x, ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, format!("Back to {to}")));
    let color = if response.hovered() || response.has_focus() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let top_left = Align2::LEFT_CENTER
        .anchor_size(rect.left_center(), galley.size())
        .min;
    ui.painter().galley(top_left, galley, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub const SEGMENT_HEIGHT: f32 = 26.0;
const SEGMENT_PADDING: f32 = 12.0;
/// The space between the frame of a segmented control and its chosen fill.
const SEGMENT_INSET: f32 = 2.0;

/// One choice among a few, as labels side by side in one rounded frame with
/// the chosen one filled, such as a zone's sections. Each option reads as
/// `role` with its selected state, named `name(label)`. Returns the option
/// clicked this frame.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str)],
    chosen: T,
    role: Role,
    name: impl Fn(&str) -> String,
) -> Option<T> {
    let font = FontId::proportional(13.5);
    let galleys: Vec<Arc<Galley>> = options
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), Color32::PLACEHOLDER)
        })
        .collect();
    let widths: Vec<f32> = galleys
        .iter()
        .map(|g| g.size().x + 2.0 * SEGMENT_PADDING)
        .collect();
    let size = vec2(widths.iter().sum(), SEGMENT_HEIGHT);
    let (frame, _) = ui.allocate_exact_size(size, Sense::hover());
    let visuals = ui.visuals();
    let (fill, stroke) = (
        visuals.faint_bg_color,
        visuals.widgets.noninteractive.bg_stroke,
    );
    ui.painter()
        .rect(frame, 7.0, fill, stroke, StrokeKind::Inside);
    let mut clicked = None;
    let mut left = frame.left();
    for (((option, label), galley), width) in options.iter().zip(galleys).zip(widths) {
        let rect = Rect::from_min_size(egui::pos2(left, frame.top()), vec2(width, size.y));
        left += width;
        let name = name(label);
        let response = ui.interact(rect, Id::unique(("segment", name.as_str())), Sense::click());
        let selected = *option == chosen;
        if role == Role::Tab {
            response.widget_info(|| WidgetInfo::labeled(Role::Tab, true, &name));
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_selected(selected));
        } else {
            response.widget_info(|| WidgetInfo::selected(role, true, selected, &name));
        }
        let visuals = ui.visuals();
        let color = if selected {
            ui.painter().rect_filled(
                rect.shrink(SEGMENT_INSET),
                5.0,
                visuals.selection.bg_fill.gamma_multiply(0.45),
            );
            visuals.strong_text_color()
        } else if response.hovered() || response.has_focus() {
            visuals.text_color()
        } else {
            visuals.weak_text_color()
        };
        let top_left = rect.center() - galley.size() / 2.0;
        ui.painter().galley(top_left, galley, color);
        if response.clicked() {
            clicked = Some(*option);
        }
    }
    clicked
}

/// A form field's label in a column of its own, as tall as the field
/// beside it so the two line up.
pub fn form_label(ui: &mut Ui, text: &str, height: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(FORM_LABEL_WIDTH, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.5),
        ui.visuals().weak_text_color(),
    );
    response
}

/// Small weak text on one line that reads as a label, such as a Topic's
/// link counts.
pub fn weak_note(ui: &mut Ui, text: String) {
    let color = ui.visuals().weak_text_color();
    let galley = ui
        .painter()
        .layout_no_wrap(text, FontId::proportional(13.0), color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, galley.text()));
    ui.painter().galley(rect.min, galley, color);
}
