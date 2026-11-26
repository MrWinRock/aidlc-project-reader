use eframe::egui::{self, Color32, CursorIcon, Response, Stroke};

pub const CANVAS: Color32 = Color32::from_rgb(24, 24, 28);
pub const CHROME: Color32 = Color32::from_rgb(33, 33, 39);
pub const PANEL: Color32 = Color32::from_rgb(40, 40, 49);
pub const INK: Color32 = Color32::from_rgb(239, 237, 245);
pub const MUTED: Color32 = Color32::from_rgb(187, 183, 202);
pub const RULE: Color32 = Color32::from_rgb(69, 67, 78);
pub const ACCENT: Color32 = Color32::from_rgb(206, 186, 255);
pub const AMBER: Color32 = Color32::from_rgb(255, 205, 139);
pub const GREEN: Color32 = Color32::from_rgb(141, 221, 183);
pub const RED: Color32 = Color32::from_rgb(255, 164, 179);

const CONTROL_BORDER: Color32 = Color32::from_rgb(129, 118, 144);
const HOVER: Color32 = Color32::from_rgb(54, 48, 65);
const SELECTION: Color32 = Color32::from_rgb(69, 54, 96);

pub trait ClickableResponse {
    fn with_pointer(self) -> Self;
}

impl ClickableResponse for Response {
    fn with_pointer(self) -> Self {
        self.on_hover_cursor(CursorIcon::PointingHand)
    }
}

pub fn apply(context: &egui::Context) {
    context.set_theme(egui::Theme::Dark);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = CANVAS;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = CANVAS;
    visuals.faint_bg_color = PANEL;
    visuals.code_bg_color = CHROME;
    visuals.override_text_color = Some(INK);
    visuals.weak_text_color = Some(MUTED);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = SELECTION;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, RULE);
    visuals.widgets.inactive.weak_bg_fill = PANEL;
    visuals.widgets.inactive.bg_fill = PANEL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, CONTROL_BORDER);
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.weak_bg_fill = SELECTION;
    visuals.widgets.active.bg_fill = SELECTION;
    visuals.widgets.active.bg_stroke = visuals.selection.stroke;
    visuals.widgets.open = visuals.widgets.active;
    context.set_visuals(visuals);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_targets_use_a_hand_and_text_fields_keep_an_ibeam() {
        let context = egui::Context::default();
        apply(&context);
        let mut text = String::new();
        let mut frame = |pointer: Option<egui::Pos2>| {
            let input = egui::RawInput {
                events: pointer.into_iter().map(egui::Event::PointerMoved).collect(),
                ..Default::default()
            };
            let mut button_center = egui::Pos2::ZERO;
            let mut field_center = egui::Pos2::ZERO;
            let output = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    button_center = ui.button("Open record").with_pointer().rect.center();
                    field_center = ui.text_edit_singleline(&mut text).rect.center();
                });
            });
            (
                output.platform_output.cursor_icon,
                button_center,
                field_center,
            )
        };
        let (_, button_center, field_center) = frame(None);
        assert_eq!(frame(Some(button_center)).0, CursorIcon::PointingHand);
        assert_eq!(frame(Some(field_center)).0, CursorIcon::Text);
    }
}
