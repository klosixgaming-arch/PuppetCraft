use eframe::egui::{self, Color32, Stroke, Visuals};
use serde::{Deserialize, Serialize};

use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemePreset {
    #[default]
    DarkStudio,
    HighContrastDark,
    LightStudio,
}

impl ThemePreset {
    pub const ALL: [Self; 3] = [Self::DarkStudio, Self::HighContrastDark, Self::LightStudio];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DarkStudio => "Dark Studio",
            Self::HighContrastDark => "High-Contrast Dark",
            Self::LightStudio => "Light Studio",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeFile {
    pub name: String,
    pub preset: ThemePreset,
    pub accent_rgb: [u8; 3],
}

impl Default for ThemeFile {
    fn default() -> Self {
        Self::from_preset(ThemePreset::DarkStudio)
    }
}

impl ThemeFile {
    #[must_use]
    pub fn from_preset(preset: ThemePreset) -> Self {
        let accent_rgb = match preset {
            ThemePreset::DarkStudio | ThemePreset::LightStudio => [0x26, 0x80, 0xEB],
            ThemePreset::HighContrastDark => [0x4B, 0x9C, 0xFF],
        };
        Self { name: preset.label().to_owned(), preset, accent_rgb }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let accent = Color32::from_rgb(self.accent_rgb[0], self.accent_rgb[1], self.accent_rgb[2]);
        match self.preset {
            ThemePreset::DarkStudio => {
                theme::apply_studio_theme(ctx);
                let mut style = (*ctx.style()).clone();
                style.visuals.selection.bg_fill = accent;
                ctx.set_style(style);
            }
            ThemePreset::HighContrastDark => {
                theme::apply_studio_theme(ctx);
                let mut style = (*ctx.style()).clone();
                style.visuals.override_text_color = Some(Color32::WHITE);
                style.visuals.panel_fill = Color32::from_rgb(0x0D, 0x0D, 0x0F);
                style.visuals.window_fill = Color32::from_rgb(0x14, 0x14, 0x18);
                style.visuals.extreme_bg_color = Color32::BLACK;
                style.visuals.selection.bg_fill = accent;
                style.visuals.window_stroke = Stroke::new(1.5_f32, Color32::from_rgb(0xB8, 0xD8, 0xFF));
                style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x98, 0x98, 0xA8));
                style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, Color32::from_rgb(0x70, 0xC0, 0xFF));
                ctx.set_style(style);
            }
            ThemePreset::LightStudio => {
                let mut visuals = Visuals::light();
                visuals.selection.bg_fill = accent;
                visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
                let mut style = (*ctx.style()).clone();
                style.visuals = visuals;
                ctx.set_style(style);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_file_serializes_and_deserializes_cleanly() {
        let tf = ThemeFile { name: "High Contrast".to_owned(), preset: ThemePreset::HighContrastDark, accent_rgb: [0x4B, 0x9C, 0xFF] };
        let json = serde_json::to_string(&tf).expect("serialize theme");
        let parsed: ThemeFile = serde_json::from_str(&json).expect("deserialize theme");
        assert_eq!(parsed, tf);
    }
}
