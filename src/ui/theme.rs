use eframe::egui::{self, Color32, CornerRadius, Stroke, Style, Visuals};

// Paleta oscura minimalista inspirada en reproductores audiófilos modernos.
// Todos los colores son sRGB opacos (`from_rgb`) para evitar errores de alpha premultiplicado.
pub const BG_CANVAS: Color32 = Color32::from_rgb(13, 15, 20);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(18, 21, 28);
pub const BG_SURFACE: Color32 = Color32::from_rgb(24, 28, 37);
pub const BG_SURFACE_HOVER: Color32 = Color32::from_rgb(33, 39, 51);
pub const BG_ROW_ALT: Color32 = Color32::from_rgb(18, 21, 28);
pub const BG_PLAYER_BAR: Color32 = Color32::from_rgb(16, 19, 25);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(38, 44, 58);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 244, 249);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(156, 166, 184);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(104, 114, 134);

pub const ACCENT: Color32 = Color32::from_rgb(32, 212, 142);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(56, 230, 162);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(20, 52, 43);
pub const ACCENT_MUTED: Color32 = Color32::from_rgb(34, 72, 58);

pub const DANGER: Color32 = Color32::from_rgb(235, 87, 87);
pub const DANGER_SOFT: Color32 = Color32::from_rgb(58, 24, 29);

/// Aplica el tema oscuro personalizado sobre el `egui::Context`.
pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = BG_SURFACE;
    visuals.extreme_bg_color = BG_SIDEBAR;
    visuals.faint_bg_color = BG_SURFACE;

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_SURFACE;
    visuals.widgets.inactive.weak_bg_fill = BG_SURFACE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = BG_SURFACE_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_SURFACE_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.scroll.bar_width = 6.0;

    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style);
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
pub fn custom_slider(ui: &mut egui::Ui, width: f32, value: f32, enabled: bool) -> SliderOutput {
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

        // Fondo de la barra
        painter.rect_filled(track_rect, radius, BORDER_SUBTLE);

        // Progreso pintado
        let fill_w = track_rect.width() * display_val;
        if fill_w > 0.5 {
            let fill_rect = egui::Rect::from_min_max(
                track_rect.min,
                egui::pos2(track_rect.left() + fill_w, track_rect.max.y),
            );
            let fill_color = if !enabled {
                TEXT_MUTED
            } else if response.hovered() || dragging {
                ACCENT_HOVER
            } else {
                ACCENT
            };
            painter.rect_filled(fill_rect, radius, fill_color);
        }

        // Indicador circular (thumb) al pasar el mouse o arrastrar
        if enabled && (response.hovered() || dragging) {
            let knob_x = track_rect.left() + fill_w;
            painter.circle_filled(egui::pos2(knob_x, cy), 6.0, TEXT_PRIMARY);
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
