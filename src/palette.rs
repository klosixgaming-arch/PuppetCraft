use eframe::egui::{self, Color32, Key, Margin};
use puppetcraft_engine::{CommandSpec, Session};

use crate::theme;
use crate::theme_file::ThemePreset;

#[derive(Debug, Default)]
pub struct CommandPalette {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    focus_input: bool,
}

#[derive(Debug, Clone)]
pub enum PaletteOutcome {
    ExecuteCommand(String),
    SetTheme(ThemePreset),
}

impl CommandPalette {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.query.clear();
            self.selected = 0;
            self.focus_input = true;
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<PaletteOutcome> {
        if !self.open {
            return None;
        }

        let mut outcome = None;
        let query_lower = self.query.to_ascii_lowercase();

        let mut items: Vec<(String, String, PaletteOutcome)> = Session::commands()
            .into_iter()
            .filter(|c: &CommandSpec| {
                query_lower.is_empty()
                    || c.id.to_ascii_lowercase().contains(&query_lower)
                    || c.label.to_ascii_lowercase().contains(&query_lower)
                    || c.description.to_ascii_lowercase().contains(&query_lower)
            })
            .map(|c| (format!("{}  ({})", c.label, c.id), c.description, PaletteOutcome::ExecuteCommand(c.id)))
            .collect();

        for preset in ThemePreset::ALL {
            let label = format!("Theme: {}", preset.label());
            if query_lower.is_empty() || label.to_ascii_lowercase().contains(&query_lower) {
                items.push((label, "Switch interface colour theme.".to_owned(), PaletteOutcome::SetTheme(preset)));
            }
        }

        if items.is_empty() {
            self.selected = 0;
        } else if self.selected >= items.len() {
            self.selected = items.len() - 1;
        }

        let (move_up, move_down, confirm, cancel) =
            ctx.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown), i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));

        if cancel {
            self.open = false;
            return None;
        }
        if move_up && self.selected > 0 {
            self.selected -= 1;
        }
        if move_down && !items.is_empty() && self.selected + 1 < items.len() {
            self.selected += 1;
        }
        if confirm && !items.is_empty() {
            outcome = Some(items[self.selected].2.clone());
            self.open = false;
            return outcome;
        }

        let mut still_open = self.open;
        let mut clicked_close = false;
        egui::Window::new("Command Palette")
            .open(&mut still_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 64.0))
            .default_width(480.0)
            .show(ctx, |ui| {
                let resp = ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Type a command or theme...").desired_width(f32::INFINITY));
                if self.focus_input {
                    resp.request_focus();
                    self.focus_input = false;
                }
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                    if items.is_empty() {
                        ui.label(egui::RichText::new("No matching commands.").color(theme::TEXT_MUTED));
                    }
                    for (idx, (title, desc, action)) in items.iter().enumerate() {
                        let is_selected = idx == self.selected;
                        let bg = if is_selected { theme::BG_ROW_SELECTED } else { Color32::TRANSPARENT };
                        let row = egui::Frame::NONE
                            .fill(bg)
                            .inner_margin(Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(title).color(Color32::WHITE).size(12.0));
                                    ui.label(egui::RichText::new(desc).color(theme::TEXT_MUTED).size(10.5));
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if row.clicked() {
                            outcome = Some(action.clone());
                            clicked_close = true;
                        }
                    }
                });
            });
        self.open = still_open && !clicked_close;
        outcome
    }
}
