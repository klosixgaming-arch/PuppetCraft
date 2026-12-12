use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2};

use crate::theme;

pub enum HomeAction {
    NewProject,
    OpenProject,
    LoadStarterPuppet(&'static str),
    SwitchToRig,
    Stub(&'static str),
}

struct StarterPuppetCard {
    name: &'static str,
    bg: Color32,
    body: Color32,
    accent: Color32,
}

struct HeroCardSpec<'a> {
    size: Vec2,
    top_color: Color32,
    bottom_color: Color32,
    title: &'a str,
    body: &'a str,
    cta: &'a str,
}

const STARTER_PUPPETS: &[StarterPuppetCard] = &[
    StarterPuppetCard {
        name: "Studio Trio",
        bg: Color32::from_rgb(0x6E, 0x26, 0x62),
        body: Color32::from_rgb(0xE8, 0xB8, 0x7A),
        accent: Color32::from_rgb(0x4C, 0x9F, 0x70),
    },
    StarterPuppetCard {
        name: "Sketch Boy",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x46, 0x68, 0xB8),
        accent: Color32::from_rgb(0xE6, 0xC2, 0x9F),
    },
    StarterPuppetCard {
        name: "Violet Host",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x74, 0x3A, 0x9B),
        accent: Color32::from_rgb(0xF0, 0xC0, 0x4C),
    },
    StarterPuppetCard {
        name: "Tin Bot",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x3B, 0x7E, 0xC2),
        accent: Color32::from_rgb(0xD9, 0x52, 0x52),
    },
    StarterPuppetCard {
        name: "Berry Monster",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0xB8, 0x33, 0x2A),
        accent: Color32::from_rgb(0xF2, 0xA9, 0x3B),
    },
    StarterPuppetCard {
        name: "Pond Frog",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x5A, 0xA8, 0x36),
        accent: Color32::from_rgb(0xD8, 0xE8, 0x7A),
    },
    StarterPuppetCard {
        name: "Star Hero",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0xD9, 0x4E, 0x34),
        accent: Color32::from_rgb(0xF5, 0xC7, 0x3B),
    },
    StarterPuppetCard {
        name: "Cool Shade",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x52, 0x5A, 0x6A),
        accent: Color32::from_rgb(0xD0, 0xD6, 0xE0),
    },
    StarterPuppetCard {
        name: "Cape Champ",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0xC9, 0x2A, 0x3E),
        accent: Color32::from_rgb(0x36, 0x6B, 0xD4),
    },
    StarterPuppetCard {
        name: "Cloud Pony",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0xE8, 0xE6, 0xEC),
        accent: Color32::from_rgb(0xE0, 0x6C, 0xB8),
    },
    StarterPuppetCard {
        name: "Blue Cat",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x36, 0xA6, 0xD9),
        accent: Color32::from_rgb(0xA4, 0xC6, 0x78),
    },
    StarterPuppetCard {
        name: "Silver Ape",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x68, 0x6C, 0x72),
        accent: Color32::from_rgb(0xA8, 0xAD, 0xB4),
    },
    StarterPuppetCard {
        name: "Pitch Striker",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0xE0, 0xE0, 0xE0),
        accent: Color32::from_rgb(0x3B, 0x9C, 0x4E),
    },
    StarterPuppetCard {
        name: "Shadow Ninja",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x1E, 0x20, 0x24),
        accent: Color32::from_rgb(0xE0, 0xB8, 0x42),
    },
    StarterPuppetCard {
        name: "Frost Yeti",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x2E, 0x7D, 0xB8),
        accent: Color32::from_rgb(0x9A, 0xD4, 0xF5),
    },
    StarterPuppetCard {
        name: "Arcane Mage",
        bg: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        body: Color32::from_rgb(0x4E, 0x35, 0x6B),
        accent: Color32::from_rgb(0x63, 0xC2, 0xF2),
    },
];

pub fn draw_home_screen(ui: &mut egui::Ui, current_project: &str, actions: &mut Vec<HomeAction>) {
    egui::Frame::NONE.fill(theme::BG_PANEL).inner_margin(Margin::symmetric(28, 22)).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            // Left column: Recent projects & actions
            ui.vertical(|ui| {
                ui.set_width(190.0);
                ui.label(egui::RichText::new("RECENT PROJECTS").color(theme::TEXT_MUTED).size(10.5).strong());
                ui.add_space(10.0);

                recent_project_row(ui, current_project, "current project");
                ui.add_space(8.0);
                recent_project_row(ui, "Starter Scene Demo", "Local template");
                ui.add_space(18.0);

                if theme::pill_button(ui, "New project...").clicked() {
                    actions.push(HomeAction::NewProject);
                }
                ui.add_space(6.0);
                if theme::pill_button(ui, "Open project...").clicked() {
                    actions.push(HomeAction::OpenProject);
                }

                ui.add_space(20.0);
                for link in ["What's new", "Help", "Community", "Provide feedback"] {
                    if ui
                        .add(egui::Label::new(egui::RichText::new(link).color(theme::TEXT_PRIMARY).size(12.0)).sense(egui::Sense::click()))
                        .clicked()
                    {
                        actions.push(HomeAction::Stub(link));
                    }
                    ui.add_space(4.0);
                }
            });

            ui.add_space(18.0);

            // Right main area: Hero cards + Starter puppets grid
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.vertical(|ui| {
                    let avail = ui.available_width();
                    let card_gap = 12.0;
                    let card_w = ((avail - card_gap * 2.0) / 3.0).max(200.0);
                    let card_h = 165.0;

                    ui.horizontal(|ui| {
                        hero_card(
                            ui,
                            &HeroCardSpec {
                                size: Vec2::new(card_w, card_h),
                                top_color: Color32::from_rgb(0x28, 0x5B, 0x73),
                                bottom_color: Color32::from_rgb(0x3B, 0x8C, 0x6E),
                                title: "Explore Quick-Start Mode",
                                body: "Animate a character in minutes with a streamlined live performance interface.",
                                cta: "Open Quick-Start",
                            },
                            || actions.push(HomeAction::SwitchToRig),
                        );
                        ui.add_space(card_gap);
                        hero_card(
                            ui,
                            &HeroCardSpec {
                                size: Vec2::new(card_w, card_h),
                                top_color: Color32::from_rgb(0x5C, 0x26, 0x26),
                                bottom_color: Color32::from_rgb(0x82, 0x3D, 0x2C),
                                title: "Learn the basics",
                                body: "Walk through rigging layers, lip-sync visemes, and recording your first take.",
                                cta: "Start first tutorial",
                            },
                            || actions.push(HomeAction::Stub("Start first tutorial")),
                        );
                        ui.add_space(card_gap);
                        hero_card(
                            ui,
                            &HeroCardSpec {
                                size: Vec2::new(card_w, card_h),
                                top_color: Color32::from_rgb(0x1E, 0x3F, 0x54),
                                bottom_color: Color32::from_rgb(0x2D, 0x5F, 0x75),
                                title: "Learn more",
                                body: "Browse guides covering mesh pins, triggers, and pure-Rust puppet rigs.",
                                cta: "Browse guides",
                            },
                            || actions.push(HomeAction::Stub("Browse guides")),
                        );
                    });

                    ui.add_space(22.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("EXAMPLE PUPPETS").color(theme::TEXT_MUTED).size(10.5).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::pill_button(ui, "See more").clicked() {
                                actions.push(HomeAction::Stub("See more example puppets"));
                            }
                        });
                    });
                    ui.add_space(10.0);

                    let cols = 8_usize;
                    let tile_gap = 10.0;
                    let tile_size = ((ui.available_width() - tile_gap * (cols as f32 - 1.0)) / cols as f32).max(96.0);

                    for chunk in STARTER_PUPPETS.chunks(cols) {
                        ui.horizontal(|ui| {
                            for (i, card) in chunk.iter().enumerate() {
                                if i > 0 {
                                    ui.add_space(tile_gap);
                                }
                                if draw_puppet_tile(ui, card, Vec2::splat(tile_size)).clicked() {
                                    actions.push(HomeAction::LoadStarterPuppet(card.name));
                                }
                            }
                        });
                        ui.add_space(tile_gap);
                    }
                });
            });
        });
    });
}

fn recent_project_row(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(0x1B, 0x20, 0x4A));
        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, theme::ACCENT_BLUE), egui::StrokeKind::Inside);
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "PC", egui::FontId::proportional(11.0), Color32::from_rgb(0x9B, 0xA8, 0xFF));
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(title).color(theme::TEXT_PRIMARY).size(12.0));
            ui.label(egui::RichText::new(subtitle).color(theme::TEXT_MUTED).size(10.5));
        });
    });
}

fn hero_card(ui: &mut egui::Ui, spec: &HeroCardSpec<'_>, mut on_click: impl FnMut()) {
    let (rect, _) = ui.allocate_exact_size(spec.size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(4), spec.top_color);
    let hill_rect = Rect::from_min_max(Pos2::new(rect.min.x, rect.center().y + 10.0), rect.max);
    painter.rect_filled(hill_rect, CornerRadius::same(4), spec.bottom_color);

    let center = Pos2::new(rect.max.x - 62.0, rect.center().y - 6.0);
    painter.circle_filled(center, 34.0, Color32::from_rgba_unmultiplied(255, 255, 255, 34));
    painter.circle_filled(Pos2::new(center.x - 11.0, center.y - 6.0), 6.0, Color32::WHITE);
    painter.circle_filled(Pos2::new(center.x + 11.0, center.y - 6.0), 6.0, Color32::WHITE);
    painter.circle_filled(Pos2::new(center.x - 10.0, center.y - 6.0), 2.5, theme::BG_APP);
    painter.circle_filled(Pos2::new(center.x + 12.0, center.y - 6.0), 2.5, theme::BG_APP);
    painter.rect_filled(
        Rect::from_center_size(Pos2::new(center.x, center.y + 42.0), Vec2::new(46.0, 34.0)),
        CornerRadius::same(8),
        Color32::from_rgba_unmultiplied(255, 255, 255, 28),
    );

    let content_rect = rect.shrink2(Vec2::new(16.0, 14.0));
    let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
    child_ui.vertical(|ui| {
        ui.add_space(26.0);
        ui.label(egui::RichText::new(spec.title).color(Color32::WHITE).size(14.5).strong());
        ui.add_space(4.0);
        ui.set_max_width(spec.size.x * 0.62);
        ui.label(egui::RichText::new(spec.body).color(Color32::from_rgb(0xE6, 0xE6, 0xE6)).size(11.5));
        ui.add_space(10.0);
        if theme::pill_button(ui, spec.cta).clicked() {
            on_click();
        }
    });
}

fn draw_puppet_tile(ui: &mut egui::Ui, card: &StarterPuppetCard, size: Vec2) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter_at(rect);
    let border = if response.hovered() { Stroke::new(1.5, theme::ACCENT_BLUE) } else { Stroke::new(1.0, theme::BORDER_SUBTLE) };
    painter.rect_filled(rect, CornerRadius::same(3), card.bg);
    painter.rect_stroke(rect, CornerRadius::same(3), border, egui::StrokeKind::Inside);

    // Simple procedural puppet preview icon
    let head_center = Pos2::new(rect.center().x, rect.min.y + size.y * 0.38);
    let head_r = size.x * 0.19;
    painter.circle_filled(head_center, head_r, card.body);
    painter.circle_filled(Pos2::new(head_center.x - head_r * 0.35, head_center.y - head_r * 0.1), head_r * 0.22, Color32::WHITE);
    painter.circle_filled(Pos2::new(head_center.x + head_r * 0.35, head_center.y - head_r * 0.1), head_r * 0.22, Color32::WHITE);
    painter.circle_filled(Pos2::new(head_center.x - head_r * 0.33, head_center.y - head_r * 0.1), head_r * 0.1, theme::BG_APP);
    painter.circle_filled(Pos2::new(head_center.x + head_r * 0.37, head_center.y - head_r * 0.1), head_r * 0.1, theme::BG_APP);

    let torso = Rect::from_center_size(Pos2::new(rect.center().x, rect.min.y + size.y * 0.68), Vec2::new(size.x * 0.36, size.y * 0.28));
    painter.rect_filled(torso, CornerRadius::same(6), card.accent);

    painter.text(
        Pos2::new(rect.center().x, rect.max.y - 10.0),
        egui::Align2::CENTER_CENTER,
        card.name,
        egui::FontId::proportional(10.0),
        theme::TEXT_MUTED,
    );
    response
}
