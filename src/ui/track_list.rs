use crate::models::{Playlist, Track, format_duration};
use crate::ui::theme;
use eframe::egui::{self, Align, CornerRadius, Layout, RichText, Stroke};
use std::path::{Path, PathBuf};

/// Acciones disparadas desde la lista de canciones (Biblioteca o Playlist).
pub enum TrackListAction {
    PlayListAt { tracks: Vec<PathBuf>, index: usize },
    PlayShuffled(Vec<PathBuf>),
    PlayNext(PathBuf),
    AddToQueue(PathBuf),
    AddToPlaylist { playlist_idx: usize, path: PathBuf },
    RemoveFromPlaylist { playlist_idx: usize, path: PathBuf },
    AddFolder,
}

#[allow(clippy::too_many_arguments)]
pub fn show_track_list(
    ui: &mut egui::Ui,
    title: &str,
    tracks: &[&Track],
    playlist_idx: Option<usize>,
    playlists: &[Playlist],
    current_playing_path: Option<&Path>,
    is_playing: bool,
    search_query: &mut String,
    is_scanning: bool,
) -> Vec<TrackListAction> {
    let mut actions = Vec::new();

    let query_lower = search_query.trim().to_lowercase();
    let filtered: Vec<&Track> = tracks
        .iter()
        .copied()
        .filter(|t| t.matches_query(&query_lower))
        .collect();

    let total_duration: f64 = filtered.iter().map(|t| t.duration_secs).sum();

    // Encabezado de la vista
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(24.0)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );
            let subtitle = if is_scanning {
                "Escaneando archivos de audio...".to_string()
            } else {
                format!(
                    "{} canciones · {}",
                    filtered.len(),
                    format_duration(total_duration)
                )
            };
            ui.label(RichText::new(subtitle).size(12.5).color(theme::TEXT_MUTED));
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Botón rápido para limpiar búsqueda cuando hay texto
            if !search_query.is_empty()
                && ui
                    .add_sized(
                        [26.0, 30.0],
                        egui::Button::new(RichText::new("×").size(14.0).color(theme::TEXT_SECONDARY)),
                    )
                    .on_hover_text("Limpiar búsqueda")
                    .clicked()
            {
                search_query.clear();
            }

            // Buscador
            ui.add_sized(
                [220.0, 30.0],
                egui::TextEdit::singleline(search_query)
                    .hint_text("Buscar título, artista o álbum...")
                    .margin(egui::Margin::symmetric(10, 6)),
            );

            ui.add_space(6.0);

            // Botón Aleatorio
            let all_paths: Vec<PathBuf> = filtered.iter().map(|t| t.path.clone()).collect();
            let has_tracks = !all_paths.is_empty();

            if ui
                .add_enabled(
                    has_tracks,
                    egui::Button::new(RichText::new("Aleatorio").size(13.0)),
                )
                .clicked()
            {
                actions.push(TrackListAction::PlayShuffled(all_paths.clone()));
            }

            // Botón Reproducir todo
            let play_btn_fill = if has_tracks {
                theme::ACCENT
            } else {
                theme::ACCENT_MUTED
            };
            let play_btn = egui::Button::new(
                RichText::new("Reproducir todo")
                    .size(13.0)
                    .strong()
                    .color(if has_tracks {
                        theme::BG_CANVAS
                    } else {
                        theme::TEXT_MUTED
                    }),
            )
            .fill(play_btn_fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8));

            if ui.add_enabled(has_tracks, play_btn).clicked() {
                actions.push(TrackListAction::PlayListAt {
                    tracks: all_paths,
                    index: 0,
                });
            }
        });
    });

    ui.add_space(12.0);

    // Estado vacío
    if tracks.is_empty() {
        show_empty_state(ui, playlist_idx.is_some(), is_scanning, &mut actions);
        return actions;
    }

    if filtered.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new("No hay canciones que coincidan con tu búsqueda.")
                    .size(14.0)
                    .color(theme::TEXT_MUTED),
            );
        });
        return actions;
    }

    // Geometría de columnas compartida entre la cabecera y cada fila (alineación exacta).
    // Reservamos 12px a la derecha para la barra de desplazamiento del ScrollArea.
    let scrollbar_gutter = 12.0;
    let table_w = (ui.available_width() - scrollbar_gutter).max(360.0);
    let cols = ColumnLayout::compute(table_w);

    // Cabecera de columnas
    let (header_rect, _) = ui.allocate_exact_size(egui::vec2(table_w, 22.0), egui::Sense::hover());
    paint_header_cell(ui, cols.num(header_rect), "#", Align::Center);
    paint_header_cell(ui, cols.title(header_rect), "TÍTULO / ARTISTA", Align::Min);
    paint_header_cell(ui, cols.album(header_rect), "ÁLBUM", Align::Min);
    paint_header_cell(ui, cols.fmt(header_rect), "FMT", Align::Center);
    paint_header_cell(ui, cols.dur(header_rect), "DURACIÓN", Align::Max);

    ui.separator();

    // Lista virtualizada (`show_rows`) con altura de fila EXACTA y fija (`48.0px`).
    // IMPORTANTE: nunca usar `horizontal_centered` aquí porque toma toda la altura del viewport.
    let row_height = 48.0;
    let visible_paths: Vec<PathBuf> = filtered.iter().map(|t| t.path.clone()).collect();

    egui::ScrollArea::vertical()
        .id_salt(("track_list_scroll", title))
        .auto_shrink([false, false])
        .show_rows(ui, row_height, filtered.len(), |ui, row_range| {
            let row_w = ui.available_width().min(table_w);
            let row_cols = ColumnLayout::compute(row_w);

            for row_idx in row_range {
                let track = filtered[row_idx];
                let is_current = current_playing_path == Some(track.path.as_path());

                // Asignamos la geometría exacta de la fila (48px)
                let (row_rect, _) =
                    ui.allocate_exact_size(egui::vec2(row_w, row_height), egui::Sense::hover());

                let menu_rect = row_cols.menu(row_rect);

                // Zona clickeable izquierda (toda la fila excepto la columna fija de acciones)
                let click_rect = egui::Rect::from_min_max(
                    row_rect.min,
                    egui::pos2((menu_rect.left() - 4.0).max(row_rect.left()), row_rect.max.y),
                );
                let row_id = ui.scope_id().with(("track_row", row_idx, &track.path));
                let row_resp = ui.interact(click_rect, row_id, egui::Sense::click());
                let row_hovered =
                    row_resp.hovered() || ui.rect_contains_pointer(row_rect);

                let bg = if is_current {
                    theme::ACCENT_SOFT
                } else if row_hovered {
                    theme::BG_SURFACE_HOVER
                } else if row_idx % 2 == 1 {
                    theme::BG_ROW_ALT
                } else {
                    egui::Color32::TRANSPARENT
                };

                let border = if is_current {
                    Stroke::new(1.0, theme::ACCENT)
                } else {
                    Stroke::NONE
                };

                ui.painter().rect(
                    row_rect,
                    CornerRadius::same(6),
                    bg,
                    border,
                    egui::StrokeKind::Inside,
                );

                if row_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }

                // 1. Columna #: número o indicador de reproducción
                let num_rect = row_cols.num(row_rect);
                let (num_str, num_color) = if is_current && is_playing {
                    ("▶".to_string(), theme::ACCENT)
                } else if is_current {
                    ("||".to_string(), theme::ACCENT)
                } else {
                    (format!("{}", row_idx + 1), theme::TEXT_MUTED)
                };
                ui.painter().text(
                    num_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    num_str,
                    egui::FontId::proportional(12.0),
                    num_color,
                );

                // 2. Columna Título + Artista (alineada a la izquierda y recortada a su ancho fijo)
                let title_rect = row_cols.title(row_rect).shrink2(egui::vec2(0.0, 6.0));
                let mut title_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(title_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                title_ui.set_clip_rect(title_rect.intersect(ui.clip_rect()));
                let title_color = if is_current {
                    theme::ACCENT
                } else {
                    theme::TEXT_PRIMARY
                };
                title_ui.add(
                    egui::Label::new(
                        RichText::new(&track.title)
                            .size(13.5)
                            .strong()
                            .color(title_color),
                    )
                    .truncate()
                    .selectable(false),
                );
                title_ui.add(
                    egui::Label::new(
                        RichText::new(&track.artist)
                            .size(11.5)
                            .color(theme::TEXT_SECONDARY),
                    )
                    .truncate()
                    .selectable(false),
                );

                // 3. Columna Álbum (alineada a la izquierda y recortada a su ancho fijo)
                let album_rect = row_cols.album(row_rect);
                let mut album_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(album_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                album_ui.set_clip_rect(album_rect.intersect(ui.clip_rect()));
                album_ui.add(
                    egui::Label::new(
                        RichText::new(&track.album)
                            .size(12.5)
                            .color(theme::TEXT_SECONDARY),
                    )
                    .truncate()
                    .selectable(false),
                );

                // 4. Columna Formato (centrada en su columna fija)
                let fmt_rect = row_cols.fmt(row_rect);
                ui.painter().text(
                    fmt_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    &track.format,
                    egui::FontId::proportional(10.5),
                    theme::TEXT_MUTED,
                );

                // 5. Columna Duración (alineada a la derecha en su columna fija)
                let dur_rect = row_cols.dur(row_rect);
                ui.painter().text(
                    egui::pos2(dur_rect.right(), dur_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    format_duration(track.duration_secs),
                    egui::FontId::proportional(12.0),
                    theme::TEXT_SECONDARY,
                );

                // 6. Columna Acciones ("...") fija en el borde derecho de TODAS las filas
                let mut menu_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(menu_rect)
                        .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                );
                // Estilo limpio y discreto: sin borde grueso en reposo, se resalta al pasar el mouse.
                let dots_color = if row_hovered || is_current {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_MUTED
                };
                menu_ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                menu_ui.visuals_mut().widgets.inactive.bg_fill = egui::Color32::TRANSPARENT;
                menu_ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                menu_ui.visuals_mut().widgets.hovered.weak_bg_fill = theme::BG_SURFACE;
                menu_ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;

                menu_ui.menu_button(
                    RichText::new("•••").size(11.0).color(dots_color),
                    |ui| {
                        track_context_menu(
                            ui,
                            track,
                            row_idx,
                            &visible_paths,
                            playlist_idx,
                            playlists,
                            &mut actions,
                        );
                    },
                );

                if row_resp.clicked() {
                    actions.push(TrackListAction::PlayListAt {
                        tracks: visible_paths.clone(),
                        index: row_idx,
                    });
                }

                row_resp.context_menu(|ui| {
                    track_context_menu(
                        ui,
                        track,
                        row_idx,
                        &visible_paths,
                        playlist_idx,
                        playlists,
                        &mut actions,
                    );
                });
            }
        });

    actions
}

/// Calcula los rangos horizontales fijos de cada columna para que cabecera y filas queden alineadas.
struct ColumnLayout {
    num_x: (f32, f32),
    title_x: (f32, f32),
    album_x: (f32, f32),
    fmt_x: (f32, f32),
    dur_x: (f32, f32),
    menu_x: (f32, f32),
}

impl ColumnLayout {
    fn compute(total_w: f32) -> Self {
        let pad_l = 8.0;
        let pad_r = 8.0;
        let gap = 12.0;

        let w_num = 34.0;
        let w_fmt = 46.0;
        let w_dur = 58.0;
        let w_menu = 34.0;

        let fixed = pad_l + w_num + w_fmt + w_dur + w_menu + pad_r + gap * 5.0;
        let flex = (total_w - fixed).max(160.0);
        let w_title = flex * 0.56;
        let w_album = flex * 0.44;

        let mut x = pad_l;
        let num_x = (x, x + w_num);
        x += w_num + gap;
        let title_x = (x, x + w_title);
        x += w_title + gap;
        let album_x = (x, x + w_album);
        x += w_album + gap;
        let fmt_x = (x, x + w_fmt);
        x += w_fmt + gap;
        let dur_x = (x, x + w_dur);
        x += w_dur + gap;
        let menu_x = (x, (x + w_menu).min(total_w - pad_r).max(x + 24.0));

        Self {
            num_x,
            title_x,
            album_x,
            fmt_x,
            dur_x,
            menu_x,
        }
    }

    fn slice(row: egui::Rect, (x0, x1): (f32, f32)) -> egui::Rect {
        egui::Rect::from_min_max(
            egui::pos2(row.left() + x0, row.top()),
            egui::pos2(row.left() + x1, row.bottom()),
        )
    }

    fn num(&self, row: egui::Rect) -> egui::Rect {
        Self::slice(row, self.num_x)
    }
    fn title(&self, row: egui::Rect) -> egui::Rect {
        Self::slice(row, self.title_x)
    }
    fn album(&self, row: egui::Rect) -> egui::Rect {
        Self::slice(row, self.album_x)
    }
    fn fmt(&self, row: egui::Rect) -> egui::Rect {
        Self::slice(row, self.fmt_x)
    }
    fn dur(&self, row: egui::Rect) -> egui::Rect {
        Self::slice(row, self.dur_x)
    }
    fn menu(&self, row: egui::Rect) -> egui::Rect {
        Self::slice(row, self.menu_x)
    }
}

fn paint_header_cell(ui: &egui::Ui, rect: egui::Rect, text: &str, align: Align) {
    let (pos, anchor) = match align {
        Align::Min => (egui::pos2(rect.left(), rect.center().y), egui::Align2::LEFT_CENTER),
        Align::Center => (rect.center(), egui::Align2::CENTER_CENTER),
        Align::Max => (egui::pos2(rect.right(), rect.center().y), egui::Align2::RIGHT_CENTER),
    };
    ui.painter().text(
        pos,
        anchor,
        text,
        egui::FontId::proportional(11.0),
        theme::TEXT_MUTED,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_list_renders_multiple_rows_inside_viewport() {
        let ctx = egui::Context::default();
        let tracks: Vec<Track> = (0..70)
            .map(|i| Track {
                path: PathBuf::from(format!("song_{i}.mp3")),
                title: format!("Track {i}"),
                artist: "Artist".to_string(),
                album: "Album".to_string(),
                track_number: Some(i as u32 + 1),
                duration_secs: 180.0,
                format: "MP3".to_string(),
            })
            .collect();
        let refs: Vec<&Track> = tracks.iter().collect();
        let mut search = String::new();

        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 620.0),
            )),
            ..Default::default()
        };

        let mut output = ctx.run_ui(raw_input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = show_track_list(
                    ui,
                    "Biblioteca",
                    &refs,
                    None,
                    &[],
                    Some(tracks[0].path.as_path()),
                    true,
                    &mut search,
                    false,
                );
            });
        });

        let shape_count = output.shapes.len();
        output.textures_delta.clear();

        // Verifica que efectivamente se pintaron las filas visibles (no colapsadas ni fuera de pantalla)
        assert!(
            shape_count > 25,
            "Se esperaban muchas primitivas pintadas para las filas visibles, pero solo hubo {shape_count}"
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn track_context_menu(
    ui: &mut egui::Ui,
    track: &Track,
    row_idx: usize,
    visible_paths: &[PathBuf],
    playlist_idx: Option<usize>,
    playlists: &[Playlist],
    actions: &mut Vec<TrackListAction>,
) {
    if ui.button("Reproducir ahora").clicked() {
        actions.push(TrackListAction::PlayListAt {
            tracks: visible_paths.to_vec(),
            index: row_idx,
        });
        ui.close();
    }
    if ui.button("Reproducir a continuación").clicked() {
        actions.push(TrackListAction::PlayNext(track.path.clone()));
        ui.close();
    }
    if ui.button("Agregar a la cola").clicked() {
        actions.push(TrackListAction::AddToQueue(track.path.clone()));
        ui.close();
    }

    if !playlists.is_empty() {
        ui.separator();
        ui.menu_button("Agregar a playlist", |ui| {
            for (p_idx, pl) in playlists.iter().enumerate() {
                let already_in = pl.tracks.contains(&track.path);
                let label = if already_in {
                    RichText::new(format!("✓  {}", pl.name)).color(theme::ACCENT)
                } else {
                    RichText::new(&pl.name).color(theme::TEXT_PRIMARY)
                };
                if ui.button(label).clicked() {
                    if !already_in {
                        actions.push(TrackListAction::AddToPlaylist {
                            playlist_idx: p_idx,
                            path: track.path.clone(),
                        });
                    }
                    ui.close();
                }
            }
        });
    }

    if let Some(p_idx) = playlist_idx {
        ui.separator();
        if ui
            .button(RichText::new("Quitar de esta playlist").color(theme::DANGER))
            .clicked()
        {
            actions.push(TrackListAction::RemoveFromPlaylist {
                playlist_idx: p_idx,
                path: track.path.clone(),
            });
            ui.close();
        }
    }
}

fn show_empty_state(
    ui: &mut egui::Ui,
    is_playlist: bool,
    is_scanning: bool,
    actions: &mut Vec<TrackListAction>,
) {
    ui.vertical_centered(|ui| {
        ui.add_space(70.0);
        egui::Frame::NONE
            .fill(theme::BG_SURFACE)
            .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::same(28))
            .show(ui, |ui| {
                ui.set_max_width(420.0);
                if is_scanning {
                    ui.spinner();
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Escaneando tu biblioteca musical...")
                            .size(16.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                } else if is_playlist {
                    ui.label(
                        RichText::new("Esta playlist está vacía")
                            .size(17.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Andá a tu Biblioteca y usá clic derecho o el botón ... sobre cualquier canción para agregarla aquí.",
                        )
                        .size(13.0)
                        .color(theme::TEXT_SECONDARY),
                    );
                } else {
                    ui.label(
                        RichText::new("Tu biblioteca está lista para sonar")
                            .size(18.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Elegí una carpeta con archivos MP3, FLAC, WAV, OGG o M4A, o arrastrá archivos directamente a esta ventana.",
                        )
                        .size(13.0)
                        .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(16.0);
                    let btn = egui::Button::new(
                        RichText::new("+ Elegir carpeta de música")
                            .size(14.0)
                            .strong()
                            .color(theme::BG_CANVAS),
                    )
                    .fill(theme::ACCENT)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(8));
                    if ui.add_sized([220.0, 36.0], btn).clicked() {
                        actions.push(TrackListAction::AddFolder);
                    }
                }
            });
    });
}
