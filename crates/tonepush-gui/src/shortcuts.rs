//! The keyboard shortcuts window: ? or F1 lists the keys the editor answers.

use egui::{Sense, Ui, Vec2};

use crate::a11y;
use crate::theme;
use crate::App;

/// One shortcut: the keys, then what they do.
struct Binding {
    keys: &'static str,
    does: &'static str,
}

struct Group {
    title: &'static str,
    bindings: &'static [Binding],
}

const GROUPS: &[Group] = &[
    Group {
        title: "Anywhere",
        bindings: &[
            Binding {
                keys: "? or F1",
                does: "Show this list",
            },
            Binding {
                keys: "Ctrl+Shift+C",
                does: "Jump to the chain",
            },
            Binding {
                keys: "Ctrl+Shift+K",
                does: "Jump to the selected block's controls",
            },
            Binding {
                keys: "Ctrl+Shift+S",
                does: "Jump to the snapshots",
            },
            Binding {
                keys: "Ctrl+Shift+P",
                does: "Jump to the preset list",
            },
            Binding {
                keys: "Ctrl+Shift+H",
                does: "Speak the whole chain",
            },
            Binding {
                keys: "Ctrl+S",
                does: "Save",
            },
            Binding {
                keys: "Ctrl+Z",
                does: "Undo",
            },
            Binding {
                keys: "Ctrl+Shift+Z",
                does: "Redo",
            },
            Binding {
                keys: "Ctrl+B",
                does: "Hide or show the sidebar",
            },
            Binding {
                keys: "Ctrl+L",
                does: "Fold or open the library",
            },
            Binding {
                keys: "Ctrl+F",
                does: "Search the open library tab",
            },
            Binding {
                keys: "Ctrl+1, Ctrl+2, Ctrl+3",
                does: "Open Tones, Setlists, or Cloud",
            },
        ],
    },
    Group {
        title: "Snapshots",
        bindings: &[
            Binding {
                keys: "Ctrl+Shift+[ and ]",
                does: "Previous or next snapshot",
            },
            Binding {
                keys: "Ctrl+Shift+1 to 8",
                does: "Pick that snapshot",
            },
        ],
    },
    Group {
        title: "The chain",
        bindings: &[
            Binding {
                keys: "Left and Right",
                does: "Walk the chain in signal order",
            },
            Binding {
                keys: "Up and Down",
                does: "Change lane",
            },
            Binding {
                keys: "Home and End",
                does: "Jump to the input or the output",
            },
            Binding {
                keys: "W",
                does: "Speak this stop and its neighbours",
            },
            Binding {
                keys: "Enter",
                does: "Open the focused block's controls",
            },
            Binding {
                keys: "Tab",
                does: "Move from the chain to the block's controls",
            },
            Binding {
                keys: "Esc",
                does: "Return to the chain",
            },
            Binding {
                keys: "Insert or A",
                does: "Add a block after the focused stop",
            },
            Binding {
                keys: "Shift+Insert or Shift+A",
                does: "Add a block before the focused stop",
            },
            Binding {
                keys: "P",
                does: "Add a block on a parallel branch, when one is offered",
            },
            Binding {
                keys: "Space",
                does: "Bypass or enable the selected block, from the chain or its controls",
            },
            Binding {
                keys: "Delete",
                does: "Remove the focused block",
            },
            Binding {
                keys: "Shift+F10",
                does: "Open the focused stop's menu",
            },
            Binding {
                keys: "Shift+Left and Shift+Right",
                does: "Move a focused split or join",
            },
        ],
    },
    Group {
        title: "The model browser",
        bindings: &[
            Binding {
                keys: "Down from search",
                does: "Land on the first model",
            },
            Binding {
                keys: "Arrows",
                does: "Walk the categories or the models",
            },
            Binding {
                keys: "Enter",
                does: "Choose the focused model, or Keep a try",
            },
            Binding {
                keys: "Esc",
                does: "Close, or Put back a try",
            },
        ],
    },
];

const ROW_HEIGHT: f32 = 22.0;
const KEYS_MIN: f32 = 188.0;

/// What a screen reader says for one shortcut: the action, then the keys.
pub(crate) fn spoken(binding_does: &str, binding_keys: &str) -> String {
    format!("{binding_does}, {binding_keys}")
}

fn heading(ui: &mut Ui, title: &str) {
    let galley = ui.painter().layout_no_wrap(
        title.to_owned(),
        theme::semibold(theme::CAPTION),
        theme::muted(),
    );
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().galley(rect.min, galley, theme::muted());
    }
    a11y::name(&response, egui::accesskit::Role::Heading, title);
}

fn row(ui: &mut Ui, binding: &Binding) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, ROW_HEIGHT), Sense::click());
    if ui.is_rect_visible(rect) {
        let keys = ui.painter().layout_no_wrap(
            binding.keys.to_owned(),
            theme::medium(13.0),
            theme::text(),
        );
        let does = ui.painter().layout_no_wrap(
            binding.does.to_owned(),
            theme::regular(13.0),
            theme::text_soft(),
        );
        let keys_width = keys.size().x.max(KEYS_MIN);
        let y = rect.center().y;
        ui.painter().galley(
            egui::pos2(rect.left(), y - keys.size().y / 2.0),
            keys,
            theme::text(),
        );
        ui.painter().galley(
            egui::pos2(rect.left() + keys_width + 12.0, y - does.size().y / 2.0),
            does,
            theme::text_soft(),
        );
    }
    let label = spoken(binding.does, binding.keys);
    a11y::option(&response, label, response.has_focus());
    a11y::focus_ring(ui, &response);
    if response.has_focus() {
        response.scroll_to_me(Some(egui::Align::Center));
        // Keep arrow keys for walking this list. Without the lock, egui
        // also moves focus spatially, so one Down would skip a shortcut.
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
    }
    response
}

fn walk(ui: &Ui, rows: &[egui::Id]) {
    let Some(focused) = ui.memory(|memory| memory.focused()) else {
        return;
    };
    let Some(at) = rows.iter().position(|id| *id == focused) else {
        return;
    };
    let down = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
    let up = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
    let home = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Home));
    let end = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::End));
    let next = if home {
        Some(0)
    } else if end {
        rows.len().checked_sub(1)
    } else if down {
        Some((at + 1).min(rows.len().saturating_sub(1)))
    } else if up {
        Some(at.saturating_sub(1))
    } else {
        None
    };
    if let Some(next) = next {
        ui.memory_mut(|memory| memory.request_focus(rows[next]));
    }
}

impl App {
    /// The shortcuts window, over the editor.
    pub(crate) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        if !self.shortcuts_open {
            return;
        }
        let land = self.shortcuts_land;
        let mut landed = false;
        let (close, asked) = theme::named_dialog(
            ctx,
            "tonepush-shortcuts",
            520.0,
            Some("Keyboard shortcuts"),
            |ui| {
                theme::dialog_header(
                    ui,
                    "Keyboard shortcuts",
                    Some("On macOS, Command stands in for Ctrl. Esc or ? closes this window. Up and Down walk the list."),
                );
                let mut rows = Vec::new();
                theme::dialog_body(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(420.0)
                        .show(ui, |ui| {
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .accessibility_role(egui::accesskit::Role::ListBox)
                                    .accessibility_label("Shortcut list"),
                                |ui| {
                                    for group in GROUPS {
                                        ui.add_space(8.0);
                                        ui.scope_builder(
                                            egui::UiBuilder::new()
                                                .accessibility_role(egui::accesskit::Role::Group)
                                                .accessibility_label(group.title),
                                            |ui| {
                                                heading(ui, group.title);
                                                ui.add_space(4.0);
                                                for binding in group.bindings {
                                                    rows.push(row(ui, binding).id);
                                                }
                                            },
                                        );
                                    }
                                },
                            );
                        });
                });
                if land {
                    if let Some(first) = rows.first() {
                        ui.memory_mut(|memory| memory.request_focus(*first));
                        landed = ui.memory(|memory| memory.focused()) == Some(*first);
                    }
                }
                walk(ui, &rows);
                let mut close = false;
                theme::dialog_footer(ui, "", |ui| {
                    let button = theme::Button::new("Close").show(ui);
                    a11y::name(
                        &button,
                        egui::accesskit::Role::Button,
                        "Close keyboard shortcuts",
                    );
                    if button.clicked() {
                        close = true;
                    }
                });
                close
            },
        );
        if landed {
            self.shortcuts_land = false;
        }
        if close || asked {
            self.shortcuts_open = false;
            self.shortcuts_land = false;
        }
    }
}
