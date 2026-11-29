use crate::models::{Track, format_duration};
use crate::queue::PlaybackQueue;
use crate::ui::covers::CoverManager;
use crate::ui::theme::ThemePalette;
use crate::ui::track_list::{
    DragReorderState, compute_reorder_target, paint_drag_ghost, paint_drag_grip,
    paint_drop_indicator,
};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke};
use std::collections::HashMap;
use std::path::PathBuf;

/// Acciones disponibles en la vista de Cola de reproducción.
pub enum QueueAction {
    JumpTo(usize),
    MoveItem { from: usize, to: usize },
    Remove(usize),
    Clear,
}

#[allow(clippy::too_many_arguments)]
pub fn show_queue_view(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    queue: &PlaybackQueue,
    tracks_by_path: &HashMap<PathBuf, usize>,
    library: &[Track],
    external_tracks: &HashMap<PathBuf, Track>,
    covers: &mut CoverManager,
    drag_state: &mut Option<DragReorderState>,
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
                    .color(palette.text_primary),
            );
            let mode_text = format!(
                "{} en cola · {} · {} · Arrastrá ⋮⋮ para reordenar",
                entries.len(),
                if queue.shuffle_enabled() {
                    "Aleatorio activado"
                } else {
                    "Orden normal"
                },
                queue.repeat_mode().label()
            );
            ui.label(RichText::new(mode_text).size(12.5).color(palette.text_muted));
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(
                    !entries.is_empty(),
                    egui::Button::new(RichText::new("Limpiar cola").color(palette.danger)),
                )
                .clicked()
            {
                actions.push(QueueAction::Clear);
            }
        });
    });

    ui.add_space(12.0);

    if entries.is_empty() {
        *drag_state = None;
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(
                    "La cola está vacía. Reproducí una canción desde tu Biblioteca o agregala a la cola.",
                )
                .size(14.0)
                .color(palette.text_muted),
            );
        });
        return actions;
    }

    let total_len = entries.len();
    let row_height = 56.0;
    let spacing_y = ui.spacing().item_spacing.y;
    let row_pitch = row_height + spacing_y;
    let pointer_pos = ui.ctx().pointer_latest_pos();
    let pointer_released = ui.ctx().input(|i| i.pointer.any_released());

    egui::ScrollArea::vertical()
        .id_salt("queue_view_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_height, total_len, |ui, row_range| {
            let row_w = (ui.available_width() - 8.0).max(260.0);
            let first_visible = row_range.start;
            let mut list_top_y: Option<f32> = None;
            let mut list_left_x = 0.0_f32;
            let mut list_right_x = 0.0_f32;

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

                let is_being_dragged = drag_state
                    .as_ref()
                    .is_some_and(|d| d.source_idx == order_pos);

                let (row_rect, _) =
                    ui.allocate_exact_size(egui::vec2(row_w, row_height), egui::Sense::hover());

                if idx == first_visible {
                    list_top_y = Some(row_rect.top() - (first_visible as f32) * row_pitch);
                    list_left_x = row_rect.left();
                    list_right_x = row_rect.right();
                }

                let grip_rect = egui::Rect::from_min_max(
                    egui::pos2(row_rect.left() + 6.0, row_rect.top()),
                    egui::pos2(row_rect.left() + 26.0, row_rect.bottom()),
                );
                let right_controls_w = 156.0;
                let click_rect = egui::Rect::from_min_max(
                    egui::pos2(grip_rect.right(), row_rect.top()),
                    egui::pos2(
                        (row_rect.right() - right_controls_w).max(grip_rect.right()),
                        row_rect.max.y,
                    ),
                );

                let grip_resp = ui.interact(
                    grip_rect,
                    ui.scope_id().with(("queue_grip", order_pos, path)),
                    egui::Sense::drag(),
                );
                if grip_resp.drag_started() {
                    *drag_state = Some(DragReorderState {
                        source_idx: order_pos,
                        label: title.to_string(),
                        insert_before: order_pos,
                    });
                }
                if grip_resp.hovered() && drag_state.is_none() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }

                let row_resp = ui.interact(
                    click_rect,
                    ui.scope_id().with(("queue_row", order_pos, path)),
                    egui::Sense::click_and_drag(),
                );
                if drag_state.is_none()
                    && row_resp.dragged()
                    && row_resp.drag_delta().length() > 1.5
                {
                    *drag_state = Some(DragReorderState {
                        source_idx: order_pos,
                        label: title.to_string(),
                        insert_before: order_pos,
                    });
                }

                let hovered = drag_state.is_none()
                    && (row_resp.hovered() || ui.rect_contains_pointer(row_rect));

                let bg = if is_being_dragged {
                    palette.bg_canvas
                } else if is_current {
                    palette.accent_soft
                } else if hovered {
                    palette.bg_surface_hover
                } else {
                    palette.bg_surface
                };
                let stroke = if is_current {
                    Stroke::new(1.0, palette.accent)
                } else {
                    Stroke::new(1.0, palette.border_subtle)
                };

                ui.painter().rect(
                    row_rect,
                    CornerRadius::same(8),
                    bg,
                    stroke,
                    egui::StrokeKind::Inside,
                );

                if row_resp.hovered() && drag_state.is_none() && !grip_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if row_resp.clicked() && drag_state.is_none() {
                    actions.push(QueueAction::JumpTo(order_pos));
                }

                // 0. Agarre `⋮⋮`
                let grip_col = if grip_resp.hovered() || is_being_dragged {
                    palette.accent
                } else if hovered {
                    palette.text_secondary
                } else {
                    palette.text_muted
                };
                paint_drag_grip(ui.painter(), grip_rect, grip_col);

                // 1. Número o indicador
                let badge_rect = egui::Rect::from_min_max(
                    egui::pos2(grip_rect.right() + 2.0, row_rect.top()),
                    egui::pos2(grip_rect.right() + 30.0, row_rect.bottom()),
                );
                let (badge_str, badge_color) = if is_current && is_playing {
                    ("▶".to_string(), palette.accent)
                } else if is_current {
                    ("||".to_string(), palette.accent)
                } else {
                    (format!("{}", order_pos + 1), palette.text_muted)
                };
                ui.painter().text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    badge_str,
                    egui::FontId::proportional(12.0),
                    badge_color,
                );

                // 2. Mini carátula
                let art_rect = egui::Rect::from_center_size(
                    egui::pos2(badge_rect.right() + 22.0, row_rect.center().y),
                    egui::vec2(38.0, 38.0),
                );
                if let Some(tex) = covers.get_or_request(path) {
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().image(tex.id(), art_rect, uv, Color32::WHITE);
                } else {
                    ui.painter().rect(
                        art_rect,
                        CornerRadius::same(6),
                        palette.bg_canvas,
                        Stroke::new(1.0, palette.border_subtle),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter()
                        .circle_filled(art_rect.center(), 3.5, palette.accent);
                }

                // 3. Título + Artista
                let info_rect = egui::Rect::from_min_max(
                    egui::pos2(art_rect.right() + 10.0, row_rect.top() + 9.0),
                    egui::pos2(
                        (click_rect.right() - 8.0).max(art_rect.right() + 20.0),
                        row_rect.bottom() - 6.0,
                    ),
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
                                palette.accent
                            } else {
                                palette.text_primary
                            }),
                    )
                    .truncate()
                    .selectable(false),
                );
                info_ui.add(
                    egui::Label::new(
                        RichText::new(artist)
                            .size(11.5)
                            .color(palette.text_secondary),
                    )
                    .truncate()
                    .selectable(false),
                );

                // 4. Duración + botones rápidos ↑ / ↓ / ×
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
                    actions.push(QueueAction::MoveItem {
                        from: order_pos,
                        to: order_pos + 1,
                    });
                }
                if ctrl_ui
                    .add_enabled(order_pos > 0, egui::Button::new("↑"))
                    .on_hover_text("Subir")
                    .clicked()
                {
                    actions.push(QueueAction::MoveItem {
                        from: order_pos,
                        to: order_pos - 1,
                    });
                }
                ctrl_ui.add_space(6.0);
                ctrl_ui.label(
                    RichText::new(duration_str)
                        .size(12.0)
                        .color(palette.text_muted),
                );
            }

            if let (Some(drag), Some(top_y), Some(ptr)) =
                (drag_state.as_mut(), list_top_y, pointer_pos)
            {
                let rel_y = (ptr.y - top_y).max(0.0);
                let gap = ((rel_y / row_pitch).round() as usize).min(total_len);
                drag.insert_before = gap;

                let line_y = top_y + (gap as f32) * row_pitch - spacing_y * 0.5;
                paint_drop_indicator(
                    ui.painter(),
                    list_left_x + 4.0,
                    list_right_x - 4.0,
                    line_y,
                    palette.accent,
                );
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                paint_drag_ghost(ui.ctx(), palette, &drag.label);
            }
        });

    if pointer_released
        && let Some(drag) = drag_state.take()
        && let Some(to) = compute_reorder_target(drag.source_idx, drag.insert_before, total_len)
    {
        actions.push(QueueAction::MoveItem {
            from: drag.source_idx,
            to,
        });
    }

    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RepeatMode;

    #[test]
    fn queue_view_virtualizes_large_queue_cleanly() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::default_emerald();
        let mut covers = CoverManager::new(ctx.clone());
        let mut drag = None;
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
                let _ = show_queue_view(
                    ui,
                    &palette,
                    &queue,
                    &by_path,
                    &library,
                    &external,
                    &mut covers,
                    &mut drag,
                    true,
                );
            });
        });

        let shapes = output.shapes.len();
        output.textures_delta.clear();
        assert!(shapes > 15 && shapes < 280, "Cantidad inesperada de shapes: {shapes}");
    }
}
