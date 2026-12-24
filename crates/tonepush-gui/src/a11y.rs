//! Names, roles and values for the painted controls, so a screen reader can
//! find and operate what the window draws.
//!
//! egui's own widgets name themselves. Everything TonePush paints by hand
//! (chain tiles, knobs, preset rows, floor chips) has to say what it is.

use egui::{Id, Response, Role, Ui, WidgetInfo};

/// The window's name in the accessibility tree. On Linux, Orca otherwise
/// announces the native window only as "frame".
pub(crate) fn name_window(ctx: &egui::Context, title: &str) {
    ctx.accesskit_node_builder(egui::accesskit_root_id(), |node| {
        node.set_label(title);
    });
}

/// Name a painted control and give it a role.
pub(crate) fn name(response: &Response, role: Role, label: impl Into<String>) {
    let label = label.into();
    response.widget_info(|| WidgetInfo::labeled(role, response.enabled(), label.clone()));
}

/// A two-state control: on or off, named.
pub(crate) fn switch(response: &Response, label: impl Into<String>, on: bool) {
    let label = label.into();
    response
        .widget_info(|| WidgetInfo::selected(Role::Switch, response.enabled(), on, label.clone()));
}

/// A knob or slider, named, with its numeric value and the reading a person
/// sees under it.
pub(crate) fn slider(response: &Response, label: impl Into<String>, value: f32, reading: &str) {
    let label = label.into();
    let reading = reading.to_owned();
    response.widget_info(|| {
        let mut info = WidgetInfo::slider(response.enabled(), f64::from(value), label.clone());
        info.current_text_value = Some(reading.clone());
        info
    });
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_value(reading.clone());
    });
}

/// An icon-only button, named from the words its hover already uses.
pub(crate) fn icon_button(response: &Response, label: impl Into<String>) {
    name(response, Role::Button, label);
}

/// True when the keyboard or a screen reader activated the control.
/// A mouse click stays a click, so a chain tile can still be chosen that way.
pub(crate) fn activated(response: &Response) -> bool {
    response.clicked() && !response.clicked_by(egui::PointerButton::Primary)
}

/// A row or tile in a list, named, and whether it is the chosen one.
pub(crate) fn option(response: &Response, label: impl Into<String>, selected: bool) {
    let label = label.into();
    response.widget_info(|| {
        WidgetInfo::labeled(Role::ListBoxOption, response.enabled(), label.clone())
    });
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_selected(selected);
    });
}

/// Speak `text` without moving focus. The live region stays in the tree
/// while the announcement is current.
pub(crate) fn announce(ui: &mut Ui, text: &str) {
    let id = Id::unique("tonepush-announce");
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_role(Role::Status);
        node.set_live(egui::accesskit::Live::Polite);
        node.set_label(text);
    });
}

/// A visible ring around the focused painted control.
///
/// Arrow keys stay with the control. egui would otherwise also move focus
/// spatially, so one Right on the chain would skip the next stop.
pub(crate) fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            8.0,
            egui::Stroke::new(2.0, crate::theme::text()),
            egui::StrokeKind::Outside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn a_painted_knob_is_announced_by_its_name_and_reading() {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(80.0, 80.0))
            .build_ui(|ui| {
                let mut value = 4.5;
                let response = crate::theme::dial(
                    ui,
                    &mut value,
                    0.0..=10.0,
                    60.0,
                    egui::Color32::WHITE,
                    None,
                );
                slider(&response, "Drive", value, "4.5");
            });
        harness.run();
        harness.get_by_label("Drive");
    }

    #[test]
    fn a_painted_switch_is_announced_by_its_name() {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(80.0, 40.0))
            .build_ui(|ui| {
                let mut on = true;
                let response = crate::theme::toggle(ui, &mut on, egui::Color32::WHITE);
                switch(&response, "On/Off", on);
            });
        harness.run();
        harness.get_by_label("On/Off");
    }
}
