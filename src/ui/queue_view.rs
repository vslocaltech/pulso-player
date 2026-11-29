use crate::models::{Track, format_duration};
use crate::queue::PlaybackQueue;
use crate::ui::theme;
use eframe::egui::{self, Align, CornerRadius, Layout, RichText, Stroke};
use std::collections::HashMap;
use std::path::PathBuf;

/// Acciones disponibles en la vista de Cola de reproducción.
pub enum QueueAction {
    JumpTo(usize),
    MoveUp(usize),
    MoveDown(usize),
    Remove(usize),
    Clear,
}

pub fn show_queue_view(
    ui: &mut egui::Ui,
    queue: &PlaybackQueue,
    tracks_by_path: &HashMap<PathBuf, usize>,
    library: &[Track],
    external_tracks: &HashMap<PathBuf, Track>,
    is_playing: bool,
) -> Vec<QueueAction> {
    let mut actions = Vec::new();
    let entries = queue.ordered_entries();

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Cola de reproducción")
                    .size(24.0)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );
            let mode_text = format!(
                "{} en cola · {} · {}",
                entries.len(),
                if queue.shuffle_enabled() {
                    "Aleatorio activado"
                } else {
                    "Orden normal"
                },
                queue.repeat_mode().label()
            );
            ui.label(RichText::new(mode_text).size(12.5).color(theme::TEXT_MUTED));
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(
                    !entries.is_empty(),
                    egui::Button::new(RichText::new("Limpiar cola").color(theme::DANGER)),
                )
                .clicked()
            {
                actions.push(QueueAction::Clear);
            }
        });
    });

    ui.add_space(12.0);

    if entries.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(
                    "La cola está vacía. Reproducí una canción desde tu Biblioteca o agregala a la cola.",
                )
                .size(14.0)
                .color(theme::TEXT_MUTED),
            );
        });
        return actions;
    }

    let total_len = entries.len();
    let row_height = 54.0;

    // Lista virtualizada (`show_rows`) con rectángulos fijos: fluida incluso con miles de canciones.
    egui::ScrollArea::vertical()
        .id_salt("queue_view_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_height, total_len, |ui, row_range| {
            let row_w = (ui.available_width() - 8.0).max(260.0);

            for idx in row_range {
                let (order_pos, path, is_current) = entries[idx];
                let maybe_track = tracks_by_path
                    .get(path)
                    .and_then(|&i| library.get(i))
                    .or_else(|| external_tracks.get(path));

                let fallback_name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Desconocido");

                let title = maybe_track.map(|t| t.title.as_str()).unwrap_or(fallback_name);
                let artist = maybe_track
                    .map(|t| t.artist.as_str())
                    .unwrap_or("Archivo externo");
                let duration_str = maybe_track
                    .map(|t| format_duration(t.duration_secs))
                    .unwrap_or_else(|| "--:--".to_string());

                let (row_rect, _) =
                    ui.allocate_exact_size(egui::vec2(row_w, row_height), egui::Sense::hover());

                let right_controls_w = 164.0;
                let click_rect = egui::Rect::from_min_max(
                    row_rect.min,
                    egui::pos2((row_rect.right() - right_controls_w).max(row_rect.left()), row_rect.max.y),
                );
                let row_id = ui.scope_id().with(("queue_row", order_pos, path));
                let row_resp = ui.interact(click_rect, row_id, egui::Sense::click());
                let hovered = row_resp.hovered() || ui.rect_contains_pointer(row_rect);

                let bg = if is_current {
                    theme::ACCENT_SOFT
                } else if hovered {
                    theme::BG_SURFACE_HOVER
                } else {
                    theme::BG_SURFACE
                };
                let stroke = if is_current {
                    Stroke::new(1.0, theme::ACCENT)
                } else {
                    Stroke::new(1.0, theme::BORDER_SUBTLE)
                };

                ui.painter().rect(
                    row_rect,
                    CornerRadius::same(8),
                    bg,
                    stroke,
                    egui::StrokeKind::Inside,
                );

                if row_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if row_resp.clicked() {
                    actions.push(QueueAction::JumpTo(order_pos));
                }

                // 1. Indicador / número
                let badge_rect = egui::Rect::from_min_max(
                    egui::pos2(row_rect.left() + 8.0, row_rect.top()),
                    egui::pos2(row_rect.left() + 38.0, row_rect.bottom()),
                );
                let (badge_str, badge_color) = if is_current && is_playing {
                    ("▶".to_string(), theme::ACCENT)
                } else if is_current {
                    ("||".to_string(), theme::ACCENT)
                } else {
                    (format!("{}", order_pos + 1), theme::TEXT_MUTED)
                };
                ui.painter().text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    badge_str,
                    egui::FontId::proportional(12.0),
                    badge_color,
                );

                // 2. Título + Artista (zona fija y recortada)
                let info_rect = egui::Rect::from_min_max(
                    egui::pos2(badge_rect.right() + 6.0, row_rect.top() + 8.0),
                    egui::pos2((click_rect.right() - 8.0).max(badge_rect.right() + 10.0), row_rect.bottom() - 6.0),
                );
                let mut info_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(info_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                info_ui.set_clip_rect(info_rect.intersect(ui.clip_rect()));
                info_ui.add(
                    egui::Label::new(
                        RichText::new(title)
                            .size(13.5)
                            .strong()
                            .color(if is_current {
                                theme::ACCENT
                            } else {
                                theme::TEXT_PRIMARY
                            }),
                    )
                    .truncate()
                    .selectable(false),
                );
                info_ui.add(
                    egui::Label::new(
                        RichText::new(artist)
                            .size(11.5)
                            .color(theme::TEXT_SECONDARY),
                    )
                    .truncate()
                    .selectable(false),
                );

                // 3. Duración + controles de ordenamiento y borrado (fijos a la derecha)
                let controls_rect = egui::Rect::from_min_max(
                    egui::pos2(click_rect.right(), row_rect.top()),
                    egui::pos2(row_rect.right() - 10.0, row_rect.bottom()),
                );
                let mut ctrl_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(controls_rect)
                        .layout(Layout::right_to_left(Align::Center)),
                );

                if ctrl_ui
                    .add_sized([24.0, 24.0], egui::Button::new("×"))
                    .on_hover_text("Quitar de la cola")
                    .clicked()
                {
                    actions.push(QueueAction::Remove(order_pos));
                }
                if ctrl_ui
                    .add_enabled(order_pos + 1 < total_len, egui::Button::new("↓"))
                    .on_hover_text("Bajar")
                    .clicked()
                {
                    actions.push(QueueAction::MoveDown(order_pos));
                }
                if ctrl_ui
                    .add_enabled(order_pos > 0, egui::Button::new("↑"))
                    .on_hover_text("Subir")
                    .clicked()
                {
                    actions.push(QueueAction::MoveUp(order_pos));
                }
                ctrl_ui.add_space(6.0);
                ctrl_ui.label(
                    RichText::new(duration_str)
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            }
        });

    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RepeatMode;

    #[test]
    fn queue_view_virtualizes_large_queue_cleanly() {
        let ctx = egui::Context::default();
        let mut queue = PlaybackQueue::new(false, RepeatMode::Off);
        let paths: Vec<PathBuf> = (0..500)
            .map(|i| PathBuf::from(format!("q_song_{i}.mp3")))
            .collect();
        queue.set_from_list(paths.clone(), 0);

        let library: Vec<Track> = paths
            .iter()
            .enumerate()
            .map(|(i, p)| Track {
                path: p.clone(),
                title: format!("Queued {i}"),
                artist: "Artist".to_string(),
                album: "Album".to_string(),
                track_number: Some(i as u32 + 1),
                duration_secs: 200.0,
                format: "MP3".to_string(),
            })
            .collect();
        let by_path: HashMap<PathBuf, usize> = library
            .iter()
            .enumerate()
            .map(|(i, t)| (t.path.clone(), i))
            .collect();
        let external = HashMap::new();

        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };

        let mut output = ctx.run_ui(raw_input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = show_queue_view(ui, &queue, &by_path, &library, &external, true);
            });
        });

        let shapes = output.shapes.len();
        output.textures_delta.clear();
        // Virtualizado: pinta solo las filas visibles (~10-15), nunca las 500
        assert!(shapes > 15 && shapes < 250, "Cantidad inesperada de shapes: {shapes}");
    }
}
