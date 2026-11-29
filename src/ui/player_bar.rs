use crate::models::{RepeatMode, Track, format_duration};
use crate::ui::icons::{Icon, icon_button};
use crate::ui::theme;
use eframe::egui::{self, Align, CornerRadius, Layout, RichText, Stroke, TextureHandle};
use std::time::Duration;

/// Acciones disparadas desde la barra inferior de reproducción.
pub enum PlayerBarAction {
    TogglePlayPause,
    Next,
    Previous,
    Seek(Duration),
    SetVolume { volume: f32, persist: bool },
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
}

#[allow(clippy::too_many_arguments)]
pub fn show_player_bar(
    ui: &mut egui::Ui,
    current_track: Option<&Track>,
    cover_texture: Option<&TextureHandle>,
    is_playing: bool,
    position: Duration,
    duration: Duration,
    scrubbing_fraction: &mut Option<f32>,
    volume: f32,
    muted: bool,
    shuffle: bool,
    repeat_mode: RepeatMode,
) -> Vec<PlayerBarAction> {
    let mut actions = Vec::new();
    let total_w = ui.available_width();
    let bar_h = 68.0;

    // Reservamos toda la barra de una vez y dividimos en 3 zonas con coordenadas fijas.
    // Así los controles centrales y la barra de progreso JAMÁS se mueven según el largo del título.
    let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(total_w, bar_h), egui::Sense::hover());

    let side_w = (total_w * 0.26).clamp(180.0, 290.0);
    let left_rect = egui::Rect::from_min_max(
        bar_rect.min,
        egui::pos2((bar_rect.left() + side_w).min(bar_rect.right()), bar_rect.max.y),
    );
    let right_rect = egui::Rect::from_min_max(
        egui::pos2((bar_rect.right() - side_w).max(bar_rect.left()), bar_rect.top()),
        bar_rect.max,
    );
    let center_rect = egui::Rect::from_min_max(
        egui::pos2(left_rect.right() + 12.0, bar_rect.top()),
        egui::pos2((right_rect.left() - 12.0).max(left_rect.right() + 12.0), bar_rect.max.y),
    );
    let center_w = center_rect.width().max(200.0);

    // 1. IZQUIERDA (fija): Carátula + título + artista (recortado dentro de `left_rect`)
    let mut left_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(left_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    left_ui.set_clip_rect(left_rect.intersect(ui.clip_rect()));
    draw_cover_art(&mut left_ui, cover_texture, 56.0);
    left_ui.add_space(6.0);

    let text_rect = egui::Rect::from_min_max(
        egui::pos2((left_rect.left() + 66.0).min(left_rect.right()), left_rect.top() + 8.0),
        egui::pos2(left_rect.right(), left_rect.bottom() - 4.0),
    );
    let mut text_ui = left_ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    text_ui.set_clip_rect(text_rect.intersect(ui.clip_rect()));
    if let Some(track) = current_track {
        text_ui.add(
            egui::Label::new(
                RichText::new(&track.title)
                    .size(14.0)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            )
            .truncate()
            .selectable(false),
        );
        text_ui.add(
            egui::Label::new(
                RichText::new(&track.artist)
                    .size(12.0)
                    .color(theme::TEXT_SECONDARY),
            )
            .truncate()
            .selectable(false),
        );
        text_ui.label(
            RichText::new(&track.format)
                .size(10.0)
                .color(theme::ACCENT),
        );
    } else {
        text_ui.label(
            RichText::new("Sin reproducción")
                .size(13.5)
                .color(theme::TEXT_MUTED),
        );
        text_ui.label(
            RichText::new("Elegí una canción para empezar")
                .size(11.5)
                .color(theme::TEXT_MUTED),
        );
    }

    // 2. CENTRO (siempre exactamente centrado en la ventana): Controles + barra de progreso
    let mut center_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(center_rect)
            .layout(Layout::top_down(Align::Center)),
    );

    // Controles centrados con ancho exacto (5 botones + 4 espacios de 8px = 196px)
    let controls_w = 32.0 + 32.0 + 36.0 + 32.0 + 32.0 + 4.0 * 8.0;
    center_ui.allocate_ui_with_layout(
        egui::vec2(controls_w, 38.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            // Shuffle
            if icon_button(
                ui,
                Icon::Shuffle,
                egui::vec2(32.0, 32.0),
                if shuffle {
                    theme::ACCENT
                } else {
                    theme::TEXT_MUTED
                },
                None,
                if shuffle {
                    "Aleatorio: activado"
                } else {
                    "Aleatorio: desactivado"
                },
            )
            .clicked()
            {
                actions.push(PlayerBarAction::ToggleShuffle);
            }

            // Anterior
            if icon_button(
                ui,
                Icon::Prev,
                egui::vec2(32.0, 32.0),
                theme::TEXT_PRIMARY,
                None,
                "Anterior (Ctrl+Izq)",
            )
            .clicked()
            {
                actions.push(PlayerBarAction::Previous);
            }

            // Play / Pausa (botón circular destacado)
            if icon_button(
                ui,
                if is_playing { Icon::Pause } else { Icon::Play },
                egui::vec2(36.0, 36.0),
                theme::BG_CANVAS,
                Some(theme::ACCENT),
                "Reproducir / Pausar (Espacio)",
            )
            .clicked()
            {
                actions.push(PlayerBarAction::TogglePlayPause);
            }

            // Siguiente
            if icon_button(
                ui,
                Icon::Next,
                egui::vec2(32.0, 32.0),
                theme::TEXT_PRIMARY,
                None,
                "Siguiente (Ctrl+Der)",
            )
            .clicked()
            {
                actions.push(PlayerBarAction::Next);
            }

            // Repetir
            let (rep_icon, rep_color) = match repeat_mode {
                RepeatMode::Off => (Icon::Repeat, theme::TEXT_MUTED),
                RepeatMode::All => (Icon::Repeat, theme::ACCENT),
                RepeatMode::One => (Icon::RepeatOne, theme::ACCENT),
            };
            if icon_button(
                ui,
                rep_icon,
                egui::vec2(32.0, 32.0),
                rep_color,
                None,
                repeat_mode.label(),
            )
            .clicked()
            {
                actions.push(PlayerBarAction::CycleRepeat);
            }
        },
    );

    center_ui.add_space(2.0);

    // Barra de progreso + tiempos (sin tartamudear al arrastrar)
    let dur_secs = duration.as_secs_f64();
    let live_pos_secs = if dur_secs > 0.0 {
        position.as_secs_f64().min(dur_secs)
    } else {
        position.as_secs_f64()
    };

    let display_progress = scrubbing_fraction.unwrap_or_else(|| {
        if dur_secs > 0.0 {
            (live_pos_secs / dur_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    });
    let display_pos_secs = if let Some(frac) = *scrubbing_fraction {
        dur_secs * frac as f64
    } else {
        live_pos_secs
    };

    let progress_row_w = center_w.min(540.0);
    center_ui.allocate_ui_with_layout(
        egui::vec2(progress_row_w, 22.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_sized(
                [42.0, 18.0],
                egui::Label::new(
                    RichText::new(format_duration(display_pos_secs))
                        .size(11.0)
                        .color(theme::TEXT_MUTED),
                ),
            );

            let bar_w = (progress_row_w - 102.0).max(80.0);
            let can_seek = current_track.is_some() && dur_secs > 0.0;
            let slider = theme::custom_slider(ui, bar_w, display_progress, can_seek);

            if slider.dragging {
                if let Some(frac) = slider.value {
                    *scrubbing_fraction = Some(frac);
                }
            } else if slider.committed {
                if let Some(frac) = slider.value.or(*scrubbing_fraction) {
                    let target = Duration::from_secs_f64(dur_secs * frac as f64);
                    actions.push(PlayerBarAction::Seek(target));
                }
                *scrubbing_fraction = None;
            } else {
                *scrubbing_fraction = None;
            }

            ui.add_sized(
                [42.0, 18.0],
                egui::Label::new(
                    RichText::new(format_duration(dur_secs))
                        .size(11.0)
                        .color(theme::TEXT_MUTED),
                ),
            );
        },
    );

    // 3. DERECHA (fija al borde derecho): Volumen y silencio
    let mut right_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    let effective = if muted { 0.0 } else { volume };
    right_ui.add_sized(
        [34.0, 18.0],
        egui::Label::new(
            RichText::new(format!("{:>3}%", (effective * 100.0).round() as u32))
                .size(11.0)
                .color(theme::TEXT_MUTED),
        ),
    );

    let slider_w = (side_w - 86.0).clamp(60.0, 110.0);
    let vol_slider = theme::custom_slider(&mut right_ui, slider_w, effective, true);
    if let Some(v) = vol_slider.value {
        actions.push(PlayerBarAction::SetVolume {
            volume: v,
            persist: vol_slider.committed,
        });
    } else if vol_slider.committed {
        // Si el usuario soltó el arrastre fuera del deslizador, igual persistimos el volumen final.
        actions.push(PlayerBarAction::SetVolume {
            volume,
            persist: true,
        });
    }

    let vol_icon = if muted || volume <= 0.001 {
        Icon::VolumeMute
    } else if volume < 0.5 {
        Icon::VolumeLow
    } else {
        Icon::VolumeHigh
    };
    if icon_button(
        &mut right_ui,
        vol_icon,
        egui::vec2(28.0, 28.0),
        if muted {
            theme::TEXT_MUTED
        } else {
            theme::TEXT_PRIMARY
        },
        None,
        "Silenciar (M)",
    )
    .clicked()
    {
        actions.push(PlayerBarAction::ToggleMute);
    }

    actions
}

fn draw_cover_art(ui: &mut egui::Ui, texture: Option<&TextureHandle>, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let rounding = CornerRadius::same(8);

    if let Some(tex) = texture {
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter()
            .image(tex.id(), rect, uv, egui::Color32::WHITE);
        ui.painter().rect_stroke(
            rect,
            rounding,
            Stroke::new(1.0, theme::BORDER_SUBTLE),
            egui::StrokeKind::Inside,
        );
    } else {
        // Placeholder minimalista estilo vinilo cuando la canción no trae carátula
        ui.painter().rect(
            rect,
            rounding,
            theme::BG_SURFACE,
            Stroke::new(1.0, theme::BORDER_SUBTLE),
            egui::StrokeKind::Inside,
        );
        ui.painter()
            .circle_stroke(rect.center(), size * 0.30, Stroke::new(2.0, theme::TEXT_MUTED));
        ui.painter()
            .circle_filled(rect.center(), size * 0.09, theme::ACCENT);
    }
}
