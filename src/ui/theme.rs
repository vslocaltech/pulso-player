use eframe::egui::{self, Color32, CornerRadius, Stroke, Style, Visuals};
use serde::{Deserialize, Serialize};

/// Paleta completa de tokens semánticos usados en toda la interfaz de Pulso.
/// Todos los colores son sRGB opacos (`from_rgb`) para garantizar consistencia visual.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemePalette {
    pub id: String,
    pub name: String,
    pub is_light: bool,
    pub is_builtin: bool,

    pub bg_canvas: Color32,
    pub bg_sidebar: Color32,
    pub bg_surface: Color32,
    pub bg_surface_hover: Color32,
    pub bg_row_alt: Color32,
    pub bg_player_bar: Color32,

    pub border_subtle: Color32,

    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_muted: Color32,
    pub text_on_accent: Color32,

    pub danger: Color32,
    pub danger_soft: Color32,
}

/// Representación JSON limpia y compartible de un tema (`themes/*.json`).
/// Solo requiere `name`, `bg_canvas` y `accent`; cualquier otro token omitido
/// se deriva automáticamente manteniendo contraste WCAG.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ThemeJson {
    pub name: String,
    #[serde(default)]
    pub is_light: bool,
    pub bg_canvas: String,
    pub accent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_sidebar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_surface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_surface_hover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_row_alt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_player_bar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_subtle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_primary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_secondary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_muted: Option<String>,
}

impl ThemePalette {
    /// Deriva automáticamente una paleta completa y con contraste seguro a partir de
    /// solo 2 colores semilla (`bg_canvas` y `accent`) + modo claro/oscuro.
    pub fn derive_from_seeds(
        id: impl Into<String>,
        name: impl Into<String>,
        bg_canvas: Color32,
        accent: Color32,
        is_light: bool,
        is_builtin: bool,
    ) -> Self {
        let lift_target = if is_light {
            Color32::WHITE
        } else {
            Color32::from_rgb(235, 240, 250)
        };
        let shade_target = if is_light {
            Color32::from_rgb(160, 170, 188)
        } else {
            Color32::BLACK
        };

        let bg_sidebar = if is_light {
            mix_rgb(bg_canvas, shade_target, 0.14)
        } else {
            mix_rgb(bg_canvas, lift_target, 0.028)
        };
        let bg_surface = if is_light {
            mix_rgb(bg_canvas, lift_target, 0.72)
        } else {
            mix_rgb(bg_canvas, lift_target, 0.062)
        };
        let bg_surface_hover = if is_light {
            mix_rgb(bg_canvas, shade_target, 0.16)
        } else {
            mix_rgb(bg_canvas, lift_target, 0.105)
        };
        let bg_row_alt = if is_light {
            mix_rgb(bg_canvas, shade_target, 0.07)
        } else {
            mix_rgb(bg_canvas, lift_target, 0.025)
        };
        let bg_player_bar = if is_light {
            mix_rgb(bg_canvas, lift_target, 0.85)
        } else {
            mix_rgb(bg_canvas, lift_target, 0.018)
        };

        let border_subtle = if is_light {
            mix_rgb(bg_canvas, Color32::from_rgb(110, 122, 140), 0.30)
        } else {
            mix_rgb(bg_canvas, lift_target, 0.145)
        };

        let text_primary = if is_light {
            Color32::from_rgb(22, 26, 34)
        } else {
            Color32::from_rgb(241, 244, 249)
        };
        let text_secondary = if is_light {
            Color32::from_rgb(82, 92, 108)
        } else {
            Color32::from_rgb(156, 166, 184)
        };
        let text_muted = if is_light {
            Color32::from_rgb(126, 136, 154)
        } else {
            Color32::from_rgb(104, 114, 134)
        };

        let accent_hover = if is_light {
            mix_rgb(accent, Color32::BLACK, 0.12)
        } else {
            mix_rgb(accent, Color32::WHITE, 0.18)
        };
        let accent_soft = if is_light {
            mix_rgb(bg_canvas, accent, 0.16)
        } else {
            mix_rgb(bg_canvas, accent, 0.18)
        };
        let accent_muted = if is_light {
            mix_rgb(bg_canvas, accent, 0.28)
        } else {
            mix_rgb(bg_canvas, accent, 0.25)
        };
        let text_on_accent = best_contrast_text(accent);

        let danger = if is_light {
            Color32::from_rgb(214, 54, 56)
        } else {
            Color32::from_rgb(235, 87, 87)
        };
        let danger_soft = if is_light {
            mix_rgb(Color32::WHITE, danger, 0.14)
        } else {
            mix_rgb(bg_canvas, danger, 0.22)
        };

        Self {
            id: id.into(),
            name: name.into(),
            is_light,
            is_builtin,
            bg_canvas,
            bg_sidebar,
            bg_surface,
            bg_surface_hover,
            bg_row_alt,
            bg_player_bar,
            border_subtle,
            text_primary,
            text_secondary,
            text_muted,
            accent,
            accent_hover,
            accent_soft,
            accent_muted,
            text_on_accent,
            danger,
            danger_soft,
        }
    }

    /// Recomputa los tokens derivados del acento (`accent_hover`, `accent_soft`, `text_on_accent`).
    pub fn recompute_accent_tokens(&mut self) {
        self.accent_hover = if self.is_light {
            mix_rgb(self.accent, Color32::BLACK, 0.12)
        } else {
            mix_rgb(self.accent, Color32::WHITE, 0.18)
        };
        self.accent_soft = mix_rgb(self.bg_canvas, self.accent, if self.is_light { 0.16 } else { 0.18 });
        self.accent_muted = mix_rgb(self.bg_canvas, self.accent, if self.is_light { 0.28 } else { 0.25 });
        self.text_on_accent = best_contrast_text(self.accent);
    }

    /// Convierte esta paleta a formato JSON legible y exportable.
    pub fn to_json(&self) -> ThemeJson {
        ThemeJson {
            name: self.name.clone(),
            is_light: self.is_light,
            bg_canvas: color_to_hex(self.bg_canvas),
            accent: color_to_hex(self.accent),
            bg_sidebar: Some(color_to_hex(self.bg_sidebar)),
            bg_surface: Some(color_to_hex(self.bg_surface)),
            bg_surface_hover: Some(color_to_hex(self.bg_surface_hover)),
            bg_row_alt: Some(color_to_hex(self.bg_row_alt)),
            bg_player_bar: Some(color_to_hex(self.bg_player_bar)),
            border_subtle: Some(color_to_hex(self.border_subtle)),
            text_primary: Some(color_to_hex(self.text_primary)),
            text_secondary: Some(color_to_hex(self.text_secondary)),
            text_muted: Some(color_to_hex(self.text_muted)),
        }
    }

    /// Construye una paleta validada desde un `ThemeJson` cargado de disco.
    pub fn from_json(id: String, json: &ThemeJson) -> Result<Self, String> {
        let name = json.name.trim();
        if name.is_empty() {
            return Err("El tema JSON debe tener un campo 'name' no vacío.".to_string());
        }
        let bg_canvas = parse_hex_color(&json.bg_canvas)
            .ok_or_else(|| format!("Color hexadecimal inválido en 'bg_canvas': {}", json.bg_canvas))?;
        let accent = parse_hex_color(&json.accent)
            .ok_or_else(|| format!("Color hexadecimal inválido en 'accent': {}", json.accent))?;

        let mut pal = Self::derive_from_seeds(id, name, bg_canvas, accent, json.is_light, false);

        if let Some(c) = json.bg_sidebar.as_deref().and_then(parse_hex_color) {
            pal.bg_sidebar = c;
        }
        if let Some(c) = json.bg_surface.as_deref().and_then(parse_hex_color) {
            pal.bg_surface = c;
        }
        if let Some(c) = json.bg_surface_hover.as_deref().and_then(parse_hex_color) {
            pal.bg_surface_hover = c;
        }
        if let Some(c) = json.bg_row_alt.as_deref().and_then(parse_hex_color) {
            pal.bg_row_alt = c;
        }
        if let Some(c) = json.bg_player_bar.as_deref().and_then(parse_hex_color) {
            pal.bg_player_bar = c;
        }
        if let Some(c) = json.border_subtle.as_deref().and_then(parse_hex_color) {
            pal.border_subtle = c;
        }
        if let Some(c) = json.text_primary.as_deref().and_then(parse_hex_color) {
            pal.text_primary = c;
        }
        if let Some(c) = json.text_secondary.as_deref().and_then(parse_hex_color) {
            pal.text_secondary = c;
        }
        if let Some(c) = json.text_muted.as_deref().and_then(parse_hex_color) {
            pal.text_muted = c;
        }

        pal.recompute_accent_tokens();
        Ok(pal)
    }

    /// Tema por defecto original de Pulso (Esmeralda oscuro).
    pub fn default_emerald() -> Self {
        Self {
            id: "esmeralda".to_string(),
            name: "Esmeralda".to_string(),
            is_light: false,
            is_builtin: true,
            bg_canvas: Color32::from_rgb(13, 15, 20),
            bg_sidebar: Color32::from_rgb(18, 21, 28),
            bg_surface: Color32::from_rgb(24, 28, 37),
            bg_surface_hover: Color32::from_rgb(33, 39, 51),
            bg_row_alt: Color32::from_rgb(18, 21, 28),
            bg_player_bar: Color32::from_rgb(16, 19, 25),
            border_subtle: Color32::from_rgb(38, 44, 58),
            text_primary: Color32::from_rgb(241, 244, 249),
            text_secondary: Color32::from_rgb(156, 166, 184),
            text_muted: Color32::from_rgb(104, 114, 134),
            accent: Color32::from_rgb(32, 212, 142),
            accent_hover: Color32::from_rgb(56, 230, 162),
            accent_soft: Color32::from_rgb(20, 52, 43),
            accent_muted: Color32::from_rgb(34, 72, 58),
            text_on_accent: Color32::from_rgb(13, 15, 20),
            danger: Color32::from_rgb(235, 87, 87),
            danger_soft: Color32::from_rgb(58, 24, 29),
        }
    }
}

/// Lista de temas predefinidos cuidadosamente calibrados (oscuros y claros).
pub fn builtin_themes() -> Vec<ThemePalette> {
    let mut amoled = ThemePalette::derive_from_seeds(
        "amoled",
        "AMOLED Puro",
        Color32::from_rgb(0, 0, 0),
        Color32::from_rgb(32, 212, 142),
        false,
        true,
    );
    amoled.bg_sidebar = Color32::from_rgb(8, 9, 12);
    amoled.bg_player_bar = Color32::from_rgb(6, 7, 10);
    amoled.bg_surface = Color32::from_rgb(16, 18, 23);
    amoled.bg_surface_hover = Color32::from_rgb(25, 28, 36);
    amoled.bg_row_alt = Color32::from_rgb(9, 10, 13);
    amoled.border_subtle = Color32::from_rgb(30, 34, 44);

    let midnight = ThemePalette::derive_from_seeds(
        "midnight_violet",
        "Midnight Violet",
        Color32::from_rgb(15, 14, 26),
        Color32::from_rgb(155, 114, 255),
        false,
        true,
    );

    let amber = ThemePalette::derive_from_seeds(
        "ambar_vinilo",
        "Ámbar Vinilo",
        Color32::from_rgb(20, 17, 15),
        Color32::from_rgb(245, 165, 36),
        false,
        true,
    );

    let mut nord = ThemePalette::derive_from_seeds(
        "nord",
        "Nord Hielo",
        Color32::from_rgb(36, 41, 51),
        Color32::from_rgb(136, 192, 208),
        false,
        true,
    );
    nord.bg_sidebar = Color32::from_rgb(42, 48, 60);
    nord.bg_player_bar = Color32::from_rgb(32, 37, 46);

    let tokyo = ThemePalette::derive_from_seeds(
        "tokyo_rose",
        "Tokyo Rose",
        Color32::from_rgb(21, 22, 34),
        Color32::from_rgb(247, 118, 142),
        false,
        true,
    );

    let light = ThemePalette::derive_from_seeds(
        "claro_minimal",
        "Claro Minimal",
        Color32::from_rgb(242, 245, 249),
        Color32::from_rgb(16, 163, 106),
        true,
        true,
    );

    vec![
        ThemePalette::default_emerald(),
        amoled,
        midnight,
        amber,
        nord,
        tokyo,
        light,
    ]
}

/// Convierte un `Color32` a cadena `#RRGGBB`.
pub fn color_to_hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// Parsea una cadena `#RRGGBB` o `RRGGBB` en `Color32`.
pub fn parse_hex_color(hex: &str) -> Option<Color32> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
    let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
    let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

/// Mezcla linealmente dos colores sRGB (`t` en `0.0..=1.0`).
pub fn mix_rgb(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 {
        ((x as f32) * (1.0 - t) + (y as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// Calcula la luminancia relativa WCAG 2.1 (`0.0..=1.0`).
pub fn relative_luminance(c: Color32) -> f32 {
    let to_linear = |ch: u8| {
        let s = ch as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * to_linear(c.r()) + 0.7152 * to_linear(c.g()) + 0.0722 * to_linear(c.b())
}

/// Ratio de contraste WCAG 2.1 (`1.0..=21.0`). >= 4.5 cumple AA para texto normal.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Elige automáticamente texto oscuro o blanco para maximizar el contraste sobre `bg`.
pub fn best_contrast_text(bg: Color32) -> Color32 {
    let dark = Color32::from_rgb(13, 15, 20);
    let light = Color32::from_rgb(248, 250, 252);
    if contrast_ratio(bg, dark) >= contrast_ratio(bg, light) {
        dark
    } else {
        light
    }
}

/// Aplica el tema activo (`ThemePalette`) sobre el `egui::Context`.
pub fn apply_theme(ctx: &egui::Context, palette: &ThemePalette) {
    let mut visuals = if palette.is_light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.panel_fill = palette.bg_canvas;
    visuals.window_fill = palette.bg_surface;
    visuals.extreme_bg_color = palette.bg_sidebar;
    visuals.faint_bg_color = palette.bg_surface;

    visuals.widgets.noninteractive.bg_fill = palette.bg_surface;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = palette.bg_surface;
    visuals.widgets.inactive.weak_bg_fill = palette.bg_surface;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = palette.bg_surface_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.bg_surface_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = palette.accent_soft;
    visuals.widgets.active.weak_bg_fill = palette.accent_soft;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = palette.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.scroll.bar_width = 6.0;

    let egui_theme = if palette.is_light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    };
    ctx.set_theme(egui_theme);
    ctx.set_style_of(egui_theme, style);
}

/// Resultado de interacción con `custom_slider`.
pub struct SliderOutput {
    /// Nuevo valor normalizado (`0.0..=1.0`) mientras se arrastra o al hacer clic.
    pub value: Option<f32>,
    /// `true` cuando el usuario soltó el arrastre o hizo clic (ideal para confirmar seek o guardar).
    pub committed: bool,
    /// `true` mientras el usuario está arrastrando el deslizador.
    pub dragging: bool,
}

/// Dibuja una barra deslizable personalizada (usada para progreso y volumen).
pub fn custom_slider(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    width: f32,
    value: f32,
    enabled: bool,
) -> SliderOutput {
    let height = 18.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width.max(40.0), height),
        if enabled {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::hover()
        },
    );

    let mut new_value = None;
    let mut display_val = value.clamp(0.0, 1.0);
    let dragging = enabled && response.dragged();
    let committed = enabled && (response.drag_stopped() || response.clicked());

    if enabled
        && (response.dragged() || response.clicked() || response.drag_stopped())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let frac = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        display_val = frac;
        new_value = Some(frac);
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let track_h = if response.hovered() || dragging {
            5.0
        } else {
            4.0
        };
        let cy = rect.center().y;
        let track_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left(), cy - track_h * 0.5),
            egui::pos2(rect.right(), cy + track_h * 0.5),
        );
        let radius = CornerRadius::same((track_h * 0.5).ceil() as u8);

        painter.rect_filled(track_rect, radius, palette.border_subtle);

        let fill_w = track_rect.width() * display_val;
        if fill_w > 0.5 {
            let fill_rect = egui::Rect::from_min_max(
                track_rect.min,
                egui::pos2(track_rect.left() + fill_w, track_rect.max.y),
            );
            let fill_color = if !enabled {
                palette.text_muted
            } else if response.hovered() || dragging {
                palette.accent_hover
            } else {
                palette.accent
            };
            painter.rect_filled(fill_rect, radius, fill_color);
        }

        if enabled && (response.hovered() || dragging) {
            let knob_x = track_rect.left() + fill_w;
            painter.circle_filled(egui::pos2(knob_x, cy), 6.0, palette.text_primary);
        }
    }

    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    SliderOutput {
        value: new_value,
        committed,
        dragging,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip_and_contrast_guarantees() {
        let c = parse_hex_color("#20D48E").unwrap();
        assert_eq!(color_to_hex(c), "#20D48E");
        assert!(parse_hex_color("invalid").is_none());

        for preset in builtin_themes() {
            let text_contrast = contrast_ratio(preset.bg_canvas, preset.text_primary);
            assert!(
                text_contrast >= 4.5,
                "El preset '{}' debe cumplir contraste >= 4.5 (obtuvo {text_contrast:.2})",
                preset.name
            );
            let btn_contrast = contrast_ratio(preset.accent, preset.text_on_accent);
            assert!(
                btn_contrast >= 4.5,
                "El botón principal del preset '{}' debe tener contraste >= 4.5 (obtuvo {btn_contrast:.2})",
                preset.name
            );
        }
    }

    #[test]
    fn minimal_json_theme_derives_full_palette() {
        let raw = r##"{ "name": "Oceano", "bg_canvas": "#0B1320", "accent": "#38BDF8" }"##;
        let json: ThemeJson = serde_json::from_str(raw).unwrap();
        let pal = ThemePalette::from_json("custom:oceano".to_string(), &json).unwrap();
        assert_eq!(pal.name, "Oceano");
        assert_eq!(pal.accent, Color32::from_rgb(56, 189, 248));
        assert!(contrast_ratio(pal.bg_canvas, pal.text_primary) >= 7.0);
    }
}
