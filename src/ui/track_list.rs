use crate::models::{
    LibraryViewMode, LibraryViewSettings, Playlist, Track, TrackSortBy, format_duration,
};
use crate::ui::covers::CoverManager;
use crate::ui::icons::{Icon, paint_icon};
use crate::ui::theme::ThemePalette;
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, TextureHandle};
use std::path::{Path, PathBuf};

/// Estado compartido para arrastrar y reordenar filas (usado en Playlists y Cola).
#[derive(Clone, Debug)]
pub struct DragReorderState {
    pub source_idx: usize,
    pub label: String,
    pub insert_before: usize,
}

/// Convierte un hueco de inserción (`0..=len`) en el índice destino final para `move_item(from, to)`.
/// Devuelve `None` si el elemento terminaría en su misma posición.
pub fn compute_reorder_target(from: usize, insert_before: usize, len: usize) -> Option<usize> {
    if len <= 1 || from >= len {
        return None;
    }
    let clamped_gap = insert_before.min(len);
    if clamped_gap == from || clamped_gap == from + 1 {
        return None;
    }
    let to = if clamped_gap > from {
        clamped_gap - 1
    } else {
        clamped_gap
    };
    (to < len && to != from).then_some(to)
}

/// Pinta un agarre vectorial limpio de 6 puntos (`⋮⋮`) para arrastrar filas.
pub fn paint_drag_grip(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let c = rect.center();
    let dx = 2.6;
    let dy = 4.2;
    for col in [-dx, dx] {
        for row in [-dy, 0.0, dy] {
            painter.circle_filled(egui::pos2(c.x + col, c.y + row), 1.35, color);
        }
    }
}

/// Pinta una línea horizontal de inserción (con puntos en los extremos) durante el drag & drop.
pub fn paint_drop_indicator(painter: &egui::Painter, x0: f32, x1: f32, y: f32, color: Color32) {
    painter.line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], Stroke::new(2.5, color));
    painter.circle_filled(egui::pos2(x0 + 3.0, y), 3.5, color);
    painter.circle_filled(egui::pos2(x1 - 3.0, y), 3.5, color);
}

/// Pinta una etiqueta flotante junto al cursor mientras se arrastra una canción.
pub fn paint_drag_ghost(ctx: &egui::Context, palette: &ThemePalette, label: &str) {
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("drag_reorder_ghost"));
    let painter = ctx.layer_painter(layer);
    let text = format!("Moviendo: {label}");
    let galley = painter.layout_no_wrap(
        text,
        egui::FontId::proportional(12.5),
        palette.text_on_accent,
    );
    let pad = egui::vec2(12.0, 6.0);
    let rect = egui::Rect::from_min_size(
        pos + egui::vec2(14.0, -14.0),
        galley.size() + pad * 2.0,
    );
    painter.rect(
        rect,
        CornerRadius::same(8),
        palette.accent,
        Stroke::new(1.0, palette.border_subtle),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + pad, galley, palette.text_on_accent);
}

/// Acciones disparadas desde la lista de canciones (Biblioteca o Playlist).
pub enum TrackListAction {
    PlayListAt { tracks: Vec<PathBuf>, index: usize },
    PlayShuffled(Vec<PathBuf>),
    PlayNext(PathBuf),
    AddToQueue(PathBuf),
    AddToPlaylist { playlist_idx: usize, path: PathBuf },
    RemoveFromPlaylist { playlist_idx: usize, path: PathBuf },
    ReorderPlaylistTrack { playlist_idx: usize, from: usize, to: usize },
    ViewSettingsChanged,
    AddFolder,
}

#[allow(clippy::too_many_arguments)]
pub fn show_track_list(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    tracks: &[&Track],
    playlist_idx: Option<usize>,
    playlists: &[Playlist],
    current_playing_path: Option<&Path>,
    is_playing: bool,
    search_query: &mut String,
    is_scanning: bool,
    view_settings: &mut LibraryViewSettings,
    covers: &mut CoverManager,
    drag_state: &mut Option<DragReorderState>,
) -> Vec<TrackListAction> {
    let mut actions = Vec::new();
    let is_playlist = playlist_idx.is_some();

    let query_lower = search_query.trim().to_lowercase();
    let mut filtered: Vec<&Track> = tracks
        .iter()
        .copied()
        .filter(|t| t.matches_query(&query_lower))
        .collect();

    apply_sort(&mut filtered, view_settings, is_playlist);

    let total_duration: f64 = filtered.iter().map(|t| t.duration_secs).sum();
    let all_paths: Vec<PathBuf> = filtered.iter().map(|t| t.path.clone()).collect();
    let has_tracks = !all_paths.is_empty();

    // Se permite arrastrar para reordenar dentro de una Playlist en orden manual sin filtro de búsqueda.
    let can_drag_reorder = is_playlist
        && view_settings.sort_by == TrackSortBy::Manual
        && query_lower.is_empty()
        && view_settings.mode != LibraryViewMode::Grid;

    if !can_drag_reorder {
        *drag_state = None;
    }

    // 1. ENCABEZADO (con collage 2×2 estilo Spotify/YT Music en Playlists)
    ui.add_space(4.0);
    if is_playlist {
        show_playlist_hero_header(
            ui,
            palette,
            title,
            tracks,
            filtered.len(),
            total_duration,
            can_drag_reorder,
            has_tracks,
            &all_paths,
            covers,
            &mut actions,
        );
    } else {
        show_library_header(
            ui,
            palette,
            title,
            filtered.len(),
            total_duration,
            is_scanning,
            has_tracks,
            &all_paths,
            &mut actions,
        );
    }

    ui.add_space(10.0);

    // 2. BARRA DE HERRAMIENTAS: Buscador + Ordenar + Personalizar Vista
    show_toolbar(
        ui,
        palette,
        is_playlist,
        search_query,
        view_settings,
        &mut actions,
    );

    ui.add_space(10.0);

    // 3. ESTADOS VACÍOS
    if tracks.is_empty() {
        show_empty_state(ui, palette, is_playlist, is_scanning, &mut actions);
        return actions;
    }

    if filtered.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new("No hay canciones que coincidan con tu búsqueda.")
                    .size(14.0)
                    .color(palette.text_muted),
            );
        });
        return actions;
    }

    // 4. CONTENIDO SEGÚN MODO DE VISTA ELEGIDO
    match view_settings.mode {
        LibraryViewMode::Grid => {
            show_grid_view(
                ui,
                palette,
                title,
                &filtered,
                &all_paths,
                playlist_idx,
                playlists,
                current_playing_path,
                is_playing,
                view_settings,
                covers,
                &mut actions,
            );
        }
        LibraryViewMode::List | LibraryViewMode::Compact => {
            show_table_view(
                ui,
                palette,
                title,
                &filtered,
                &all_paths,
                playlist_idx,
                playlists,
                current_playing_path,
                is_playing,
                view_settings,
                can_drag_reorder,
                covers,
                drag_state,
                &mut actions,
            );
        }
    }

    actions
}

fn apply_sort(tracks: &mut Vec<&Track>, settings: &LibraryViewSettings, is_playlist: bool) {
    match settings.sort_by {
        TrackSortBy::Manual => {
            if !is_playlist && settings.sort_descending {
                tracks.reverse();
            }
        }
        TrackSortBy::Title => {
            tracks.sort_by_key(|t| t.title.to_lowercase());
            if settings.sort_descending {
                tracks.reverse();
            }
        }
        TrackSortBy::Artist => {
            tracks.sort_by(|a, b| {
                a.artist
                    .to_lowercase()
                    .cmp(&b.artist.to_lowercase())
                    .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            });
            if settings.sort_descending {
                tracks.reverse();
            }
        }
        TrackSortBy::Album => {
            tracks.sort_by(|a, b| {
                a.album
                    .to_lowercase()
                    .cmp(&b.album.to_lowercase())
                    .then_with(|| {
                        a.track_number
                            .unwrap_or(u32::MAX)
                            .cmp(&b.track_number.unwrap_or(u32::MAX))
                    })
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            });
            if settings.sort_descending {
                tracks.reverse();
            }
        }
        TrackSortBy::Duration => {
            tracks.sort_by(|a, b| a.duration_secs.total_cmp(&b.duration_secs));
            if settings.sort_descending {
                tracks.reverse();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_library_header(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    count: usize,
    total_duration: f64,
    is_scanning: bool,
    has_tracks: bool,
    all_paths: &[PathBuf],
    actions: &mut Vec<TrackListAction>,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(24.0)
                    .strong()
                    .color(palette.text_primary),
            );
            let subtitle = if is_scanning {
                "Escaneando archivos de audio...".to_string()
            } else {
                format!("{count} canciones · {}", format_duration(total_duration))
            };
            ui.label(RichText::new(subtitle).size(12.5).color(palette.text_muted));
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            play_action_buttons(ui, palette, has_tracks, all_paths, actions);
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn show_playlist_hero_header(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    tracks: &[&Track],
    filtered_count: usize,
    total_duration: f64,
    can_drag_reorder: bool,
    has_tracks: bool,
    all_paths: &[PathBuf],
    covers: &mut CoverManager,
    actions: &mut Vec<TrackListAction>,
) {
    // Recopilamos hasta 4 carátulas distintas para armar el collage 2×2 estilo Spotify / YT Music
    let mut collage_textures: Vec<TextureHandle> = Vec::new();
    let mut seen_albums: Vec<String> = Vec::new();
    for track in tracks {
        if collage_textures.len() >= 4 {
            break;
        }
        let key = format!("{}::{}", track.artist, track.album);
        if seen_albums.contains(&key) && tracks.len() >= 4 {
            continue;
        }
        if let Some(tex) = covers.get_or_request(&track.path) {
            seen_albums.push(key);
            collage_textures.push(tex);
        }
    }
    if collage_textures.len() < 4 {
        for track in tracks {
            if collage_textures.len() >= 4 {
                break;
            }
            if let Some(tex) = covers.get_or_request(&track.path)
                && !collage_textures.iter().any(|t| t.id() == tex.id())
            {
                collage_textures.push(tex);
            }
        }
    }

    ui.horizontal(|ui| {
        draw_playlist_collage(ui, palette, &collage_textures, 92.0);
        ui.add_space(12.0);

        ui.vertical(|ui| {
            ui.label(
                RichText::new("PLAYLIST")
                    .size(10.5)
                    .strong()
                    .color(palette.accent),
            );
            ui.label(
                RichText::new(title)
                    .size(26.0)
                    .strong()
                    .color(palette.text_primary),
            );
            let mut subtitle = format!(
                "{filtered_count} canciones · {}",
                format_duration(total_duration)
            );
            if can_drag_reorder && filtered_count > 1 {
                subtitle.push_str("  ·  Arrastrá ⋮⋮ para reordenar");
            }
            ui.label(RichText::new(subtitle).size(12.0).color(palette.text_muted));
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let play_btn = egui::Button::new(
                    RichText::new("▶  Reproducir")
                        .size(13.0)
                        .strong()
                        .color(if has_tracks {
                            palette.text_on_accent
                        } else {
                            palette.text_muted
                        }),
                )
                .fill(if has_tracks {
                    palette.accent
                } else {
                    palette.accent_muted
                })
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(16));

                if ui.add_enabled(has_tracks, play_btn).clicked() {
                    actions.push(TrackListAction::PlayListAt {
                        tracks: all_paths.to_vec(),
                        index: 0,
                    });
                }

                if ui
                    .add_enabled(
                        has_tracks,
                        egui::Button::new(RichText::new("Aleatorio").size(13.0))
                            .corner_radius(CornerRadius::same(16)),
                    )
                    .clicked()
                {
                    actions.push(TrackListAction::PlayShuffled(all_paths.to_vec()));
                }
            });
        });
    });
}

fn play_action_buttons(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    has_tracks: bool,
    all_paths: &[PathBuf],
    actions: &mut Vec<TrackListAction>,
) {
    if ui
        .add_enabled(
            has_tracks,
            egui::Button::new(RichText::new("Aleatorio").size(13.0)),
        )
        .clicked()
    {
        actions.push(TrackListAction::PlayShuffled(all_paths.to_vec()));
    }

    let play_btn_fill = if has_tracks {
        palette.accent
    } else {
        palette.accent_muted
    };
    let play_btn = egui::Button::new(
        RichText::new("Reproducir todo")
            .size(13.0)
            .strong()
            .color(if has_tracks {
                palette.text_on_accent
            } else {
                palette.text_muted
            }),
    )
    .fill(play_btn_fill)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(8));

    if ui.add_enabled(has_tracks, play_btn).clicked() {
        actions.push(TrackListAction::PlayListAt {
            tracks: all_paths.to_vec(),
            index: 0,
        });
    }
}

fn show_toolbar(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    is_playlist: bool,
    search_query: &mut String,
    settings: &mut LibraryViewSettings,
    actions: &mut Vec<TrackListAction>,
) {
    let mut settings_changed = false;

    ui.horizontal(|ui| {
        // Buscador a la izquierda
        ui.add_sized(
            [240.0, 30.0],
            egui::TextEdit::singleline(search_query)
                .hint_text("Buscar título, artista o álbum...")
                .margin(egui::Margin::symmetric(10, 6)),
        );
        if !search_query.is_empty()
            && ui
                .add_sized(
                    [26.0, 30.0],
                    egui::Button::new(RichText::new("×").size(14.0).color(palette.text_secondary)),
                )
                .on_hover_text("Limpiar búsqueda")
                .clicked()
        {
            search_query.clear();
        }

        // Controles de Vista y Orden a la derecha (estilo Spotify / YouTube Music)
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Selector de Vista y columnas visibles
            let view_label = format!("Vista: {} ▾", settings.mode.label());
            ui.menu_button(
                RichText::new(view_label)
                    .size(12.5)
                    .color(palette.text_primary),
                |ui| {
                    ui.label(
                        RichText::new("DISEÑO")
                            .size(10.5)
                            .strong()
                            .color(palette.text_muted),
                    );
                    for mode in [
                        LibraryViewMode::List,
                        LibraryViewMode::Compact,
                        LibraryViewMode::Grid,
                    ] {
                        let selected = settings.mode == mode;
                        let text = if selected {
                            RichText::new(format!("✓  {}", mode.label())).color(palette.accent)
                        } else {
                            RichText::new(format!("    {}", mode.label()))
                                .color(palette.text_primary)
                        };
                        if ui.button(text).clicked() {
                            if settings.mode != mode {
                                settings.mode = mode;
                                settings_changed = true;
                            }
                            ui.close();
                        }
                    }

                    ui.separator();
                    ui.label(
                        RichText::new("ELEMENTOS VISIBLES")
                            .size(10.5)
                            .strong()
                            .color(palette.text_muted),
                    );
                    if settings.mode == LibraryViewMode::List
                        && ui
                            .checkbox(&mut settings.show_covers, "Mostrar carátulas")
                            .changed()
                    {
                        settings_changed = true;
                    }
                    if settings.mode != LibraryViewMode::Grid {
                        if ui
                            .checkbox(&mut settings.show_album, "Mostrar columna Álbum")
                            .changed()
                        {
                            settings_changed = true;
                        }
                        if ui
                            .checkbox(&mut settings.show_format, "Mostrar formato (MP3/FLAC)")
                            .changed()
                        {
                            settings_changed = true;
                        }
                    }
                    if ui
                        .checkbox(&mut settings.show_duration, "Mostrar duración")
                        .changed()
                    {
                        settings_changed = true;
                    }
                },
            );

            ui.add_space(4.0);

            // Selector de Ordenar
            let arrow = if settings.sort_by == TrackSortBy::Manual && is_playlist {
                ""
            } else if settings.sort_descending {
                " ↓"
            } else {
                " ↑"
            };
            let sort_label = format!("Ordenar: {}{} ▾", settings.sort_by.label(is_playlist), arrow);
            ui.menu_button(
                RichText::new(sort_label)
                    .size(12.5)
                    .color(palette.text_primary),
                |ui| {
                    for sort_opt in [
                        TrackSortBy::Manual,
                        TrackSortBy::Title,
                        TrackSortBy::Artist,
                        TrackSortBy::Album,
                        TrackSortBy::Duration,
                    ] {
                        let selected = settings.sort_by == sort_opt;
                        let text = if selected {
                            RichText::new(format!("✓  {}", sort_opt.label(is_playlist)))
                                .color(palette.accent)
                        } else {
                            RichText::new(format!("    {}", sort_opt.label(is_playlist)))
                                .color(palette.text_primary)
                        };
                        if ui.button(text).clicked() {
                            if settings.sort_by == sort_opt && sort_opt != TrackSortBy::Manual {
                                settings.sort_descending = !settings.sort_descending;
                            } else {
                                settings.sort_by = sort_opt;
                                settings.sort_descending = false;
                            }
                            settings_changed = true;
                            ui.close();
                        }
                    }

                    if !(settings.sort_by == TrackSortBy::Manual && is_playlist) {
                        ui.separator();
                        let dir_text = if settings.sort_descending {
                            "Cambiar a Ascendente (↑)"
                        } else {
                            "Cambiar a Descendente (↓)"
                        };
                        if ui.button(dir_text).clicked() {
                            settings.sort_descending = !settings.sort_descending;
                            settings_changed = true;
                            ui.close();
                        }
                    }
                },
            );
        });
    });

    if settings_changed {
        actions.push(TrackListAction::ViewSettingsChanged);
    }
}

#[allow(clippy::too_many_arguments)]
fn show_table_view(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    filtered: &[&Track],
    visible_paths: &[PathBuf],
    playlist_idx: Option<usize>,
    playlists: &[Playlist],
    current_playing_path: Option<&Path>,
    is_playing: bool,
    settings: &LibraryViewSettings,
    can_drag_reorder: bool,
    covers: &mut CoverManager,
    drag_state: &mut Option<DragReorderState>,
    actions: &mut Vec<TrackListAction>,
) {
    let show_cover_col = settings.mode == LibraryViewMode::List && settings.show_covers;
    let row_height = match settings.mode {
        LibraryViewMode::Compact => 38.0,
        _ => 54.0,
    };

    let scrollbar_gutter = 12.0;
    let table_w = (ui.available_width() - scrollbar_gutter).max(360.0);
    let cols = ColumnLayout::compute(table_w, can_drag_reorder, show_cover_col, settings);

    let (header_rect, _) = ui.allocate_exact_size(egui::vec2(table_w, 22.0), egui::Sense::hover());
    paint_header_cell(ui, palette, cols.num(header_rect), "#", Align::Center);
    paint_header_cell(
        ui,
        palette,
        cols.title(header_rect),
        if settings.show_album {
            "TÍTULO / ARTISTA"
        } else {
            "TÍTULO / ARTISTA · ÁLBUM"
        },
        Align::Min,
    );
    if let Some(r) = cols.album(header_rect) {
        paint_header_cell(ui, palette, r, "ÁLBUM", Align::Min);
    }
    if let Some(r) = cols.fmt(header_rect) {
        paint_header_cell(ui, palette, r, "FMT", Align::Center);
    }
    if let Some(r) = cols.dur(header_rect) {
        paint_header_cell(ui, palette, r, "DURACIÓN", Align::Max);
    }

    ui.separator();

    let total_rows = filtered.len();
    let spacing_y = ui.spacing().item_spacing.y;
    let row_pitch = row_height + spacing_y;
    let pointer_pos = ui.ctx().pointer_latest_pos();
    let pointer_released = ui.ctx().input(|i| i.pointer.any_released());

    egui::ScrollArea::vertical()
        .id_salt(("track_list_scroll", title, settings.mode as u8))
        .auto_shrink([false, false])
        .show_rows(ui, row_height, total_rows, |ui, row_range| {
            let row_w = ui.available_width().min(table_w);
            let row_cols = ColumnLayout::compute(row_w, can_drag_reorder, show_cover_col, settings);

            let first_visible = row_range.start;
            let mut list_top_y: Option<f32> = None;
            let mut list_left_x = 0.0_f32;
            let mut list_right_x = 0.0_f32;

            for row_idx in row_range {
                let track = filtered[row_idx];
                let is_current = current_playing_path == Some(track.path.as_path());
                let is_being_dragged = drag_state
                    .as_ref()
                    .is_some_and(|d| d.source_idx == row_idx);

                let (row_rect, _) =
                    ui.allocate_exact_size(egui::vec2(row_w, row_height), egui::Sense::hover());

                if row_idx == first_visible {
                    list_top_y = Some(row_rect.top() - (first_visible as f32) * row_pitch);
                    list_left_x = row_rect.left();
                    list_right_x = row_rect.right();
                }

                let menu_rect = row_cols.menu(row_rect);
                let grip_rect = row_cols.grip(row_rect);

                // Zona clickeable (entre el agarre izquierdo y el botón de menú derecho)
                let click_left = grip_rect.map(|g| g.right()).unwrap_or(row_rect.left());
                let click_rect = egui::Rect::from_min_max(
                    egui::pos2(click_left, row_rect.top()),
                    egui::pos2((menu_rect.left() - 4.0).max(click_left), row_rect.max.y),
                );
                let row_id = ui.scope_id().with(("track_row", row_idx, &track.path));
                let row_sense = if can_drag_reorder {
                    egui::Sense::click_and_drag()
                } else {
                    egui::Sense::click()
                };
                let row_resp = ui.interact(click_rect, row_id, row_sense);

                // Agarre dedicado `⋮⋮` para drag instantáneo
                let mut grip_hovered = false;
                if let Some(g_rect) = grip_rect {
                    let g_id = ui.scope_id().with(("track_grip", row_idx, &track.path));
                    let g_resp = ui.interact(g_rect, g_id, egui::Sense::drag());
                    grip_hovered = g_resp.hovered();
                    if g_resp.drag_started() {
                        *drag_state = Some(DragReorderState {
                            source_idx: row_idx,
                            label: track.title.clone(),
                            insert_before: row_idx,
                        });
                    }
                    if grip_hovered && drag_state.is_none() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    }
                }

                // También permite iniciar drag arrastrando la fila verticalmente (> 6 px)
                if can_drag_reorder
                    && drag_state.is_none()
                    && row_resp.dragged()
                    && row_resp.drag_delta().length() > 1.5
                {
                    *drag_state = Some(DragReorderState {
                        source_idx: row_idx,
                        label: track.title.clone(),
                        insert_before: row_idx,
                    });
                }

                let row_hovered =
                    drag_state.is_none() && (row_resp.hovered() || ui.rect_contains_pointer(row_rect));

                let bg = if is_being_dragged {
                    palette.bg_surface
                } else if is_current {
                    palette.accent_soft
                } else if row_hovered {
                    palette.bg_surface_hover
                } else if row_idx % 2 == 1 {
                    palette.bg_row_alt
                } else {
                    Color32::TRANSPARENT
                };

                let border = if is_being_dragged {
                    Stroke::new(1.0, palette.border_subtle)
                } else if is_current {
                    Stroke::new(1.0, palette.accent)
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

                if row_resp.hovered() && drag_state.is_none() && !grip_hovered {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }

                // 0. Columna agarre `⋮⋮`
                if let Some(g_rect) = grip_rect {
                    let grip_color = if grip_hovered || is_being_dragged {
                        palette.accent
                    } else if row_hovered {
                        palette.text_secondary
                    } else {
                        palette.text_muted
                    };
                    paint_drag_grip(ui.painter(), g_rect, grip_color);
                }

                // 1. Columna #
                let num_rect = row_cols.num(row_rect);
                let (num_str, num_color) = if is_current && is_playing {
                    ("▶".to_string(), palette.accent)
                } else if is_current {
                    ("||".to_string(), palette.accent)
                } else {
                    (format!("{}", row_idx + 1), palette.text_muted)
                };
                ui.painter().text(
                    num_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    num_str,
                    egui::FontId::proportional(12.0),
                    num_color,
                );

                // 2. Columna Carátula (cuando está habilitada en vista Lista)
                if let Some(c_rect) = row_cols.cover(row_rect) {
                    let cover_tex = covers.get_or_request(&track.path);
                    let square = egui::Rect::from_center_size(c_rect.center(), egui::vec2(40.0, 40.0));
                    draw_small_cover(
                        ui.painter(),
                        palette,
                        square,
                        cover_tex.as_ref(),
                        row_hovered,
                        is_current && is_playing,
                    );
                }

                // 3. Columna Título + Artista (en Compacta muestra 1 línea limpia o 2 líneas compactas)
                let title_pad_y = if settings.mode == LibraryViewMode::Compact {
                    2.0
                } else {
                    8.0
                };
                let title_rect = row_cols.title(row_rect).shrink2(egui::vec2(0.0, title_pad_y));
                let mut title_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(title_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                title_ui.set_clip_rect(title_rect.intersect(ui.clip_rect()));
                let title_color = if is_being_dragged {
                    palette.text_muted
                } else if is_current {
                    palette.accent
                } else {
                    palette.text_primary
                };
                title_ui.add(
                    egui::Label::new(
                        RichText::new(&track.title)
                            .size(if settings.mode == LibraryViewMode::Compact {
                                12.5
                            } else {
                                13.5
                            })
                            .strong()
                            .color(title_color),
                    )
                    .truncate()
                    .selectable(false),
                );
                let subtitle_str = if settings.show_album {
                    track.artist.clone()
                } else {
                    format!("{} · {}", track.artist, track.album)
                };
                title_ui.add(
                    egui::Label::new(
                        RichText::new(subtitle_str)
                            .size(if settings.mode == LibraryViewMode::Compact {
                                10.5
                            } else {
                                11.5
                            })
                            .color(palette.text_secondary),
                    )
                    .truncate()
                    .selectable(false),
                );

                // 4. Columna Álbum (opcional)
                if let Some(album_rect) = row_cols.album(row_rect) {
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
                                .color(palette.text_secondary),
                        )
                        .truncate()
                        .selectable(false),
                    );
                }

                // 5. Columna Formato (opcional)
                if let Some(fmt_rect) = row_cols.fmt(row_rect) {
                    ui.painter().text(
                        fmt_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        &track.format,
                        egui::FontId::proportional(10.5),
                        palette.text_muted,
                    );
                }

                // 6. Columna Duración (opcional)
                if let Some(dur_rect) = row_cols.dur(row_rect) {
                    ui.painter().text(
                        egui::pos2(dur_rect.right(), dur_rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        format_duration(track.duration_secs),
                        egui::FontId::proportional(12.0),
                        palette.text_secondary,
                    );
                }

                // 7. Columna Acciones ("•••")
                let mut menu_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(menu_rect)
                        .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                );
                let dots_color = if row_hovered || is_current {
                    palette.text_primary
                } else {
                    palette.text_muted
                };
                menu_ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                menu_ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;
                menu_ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                menu_ui.visuals_mut().widgets.hovered.weak_bg_fill = palette.bg_surface;
                menu_ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;

                menu_ui.menu_button(
                    RichText::new("•••").size(11.0).color(dots_color),
                    |ui| {
                        track_context_menu(
                            ui,
                            palette,
                            track,
                            row_idx,
                            visible_paths,
                            playlist_idx,
                            playlists,
                            actions,
                        );
                    },
                );

                if row_resp.clicked() && drag_state.is_none() {
                    actions.push(TrackListAction::PlayListAt {
                        tracks: visible_paths.to_vec(),
                        index: row_idx,
                    });
                }

                row_resp.context_menu(|ui| {
                    track_context_menu(
                        ui,
                        palette,
                        track,
                        row_idx,
                        visible_paths,
                        playlist_idx,
                        playlists,
                        actions,
                    );
                });
            }

            // Indicador de inserción durante el drag & drop
            if let (Some(drag), Some(top_y), Some(ptr)) =
                (drag_state.as_mut(), list_top_y, pointer_pos)
            {
                let rel_y = (ptr.y - top_y).max(0.0);
                let gap = ((rel_y / row_pitch).round() as usize).min(total_rows);
                drag.insert_before = gap;

                let line_y = top_y + (gap as f32) * row_pitch - spacing_y * 0.5;
                paint_drop_indicator(ui.painter(), list_left_x + 4.0, list_right_x - 4.0, line_y, palette.accent);
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                paint_drag_ghost(ui.ctx(), palette, &drag.label);
            }
        });

    // Finaliza el reordenamiento al soltar el botón del mouse
    if pointer_released
        && let Some(drag) = drag_state.take()
        && let Some(p_idx) = playlist_idx
        && let Some(to) = compute_reorder_target(drag.source_idx, drag.insert_before, total_rows)
    {
        actions.push(TrackListAction::ReorderPlaylistTrack {
            playlist_idx: p_idx,
            from: drag.source_idx,
            to,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn show_grid_view(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    filtered: &[&Track],
    visible_paths: &[PathBuf],
    playlist_idx: Option<usize>,
    playlists: &[Playlist],
    current_playing_path: Option<&Path>,
    is_playing: bool,
    settings: &LibraryViewSettings,
    covers: &mut CoverManager,
    actions: &mut Vec<TrackListAction>,
) {
    let avail_w = (ui.available_width() - 12.0).max(200.0);
    let card_w = 166.0;
    let card_h = 224.0;
    let gap = 12.0;
    let cols = ((avail_w + gap) / (card_w + gap)).floor().max(1.0) as usize;
    let total_card_rows = filtered.len().div_ceil(cols);

    egui::ScrollArea::vertical()
        .id_salt(("track_grid_scroll", title))
        .auto_shrink([false, false])
        .show_rows(ui, card_h, total_card_rows, |ui, row_range| {
            for grid_row in row_range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for col in 0..cols {
                        let idx = grid_row * cols + col;
                        if idx >= filtered.len() {
                            break;
                        }
                        let track = filtered[idx];
                        let is_current = current_playing_path == Some(track.path.as_path());
                        let cover_tex = covers.get_or_request(&track.path);

                        let (rect, resp) = ui
                            .allocate_exact_size(egui::vec2(card_w, card_h), egui::Sense::click());

                        let bg = if is_current {
                            palette.accent_soft
                        } else if resp.hovered() {
                            palette.bg_surface_hover
                        } else {
                            palette.bg_surface
                        };
                        let border = if is_current {
                            Stroke::new(1.5, palette.accent)
                        } else {
                            Stroke::new(1.0, palette.border_subtle)
                        };

                        ui.painter().rect(
                            rect,
                            CornerRadius::same(10),
                            bg,
                            border,
                            egui::StrokeKind::Inside,
                        );

                        // Portada grande
                        let art_size = card_w - 20.0;
                        let art_rect = egui::Rect::from_min_size(
                            rect.min + egui::vec2(10.0, 10.0),
                            egui::vec2(art_size, art_size),
                        );
                        draw_small_cover(
                            ui.painter(),
                            palette,
                            art_rect,
                            cover_tex.as_ref(),
                            resp.hovered(),
                            is_current && is_playing,
                        );

                        // Texto debajo de la portada
                        let info_rect = egui::Rect::from_min_max(
                            egui::pos2(rect.left() + 10.0, art_rect.bottom() + 8.0),
                            egui::pos2(rect.right() - 10.0, rect.bottom() - 8.0),
                        );
                        let mut info_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(info_rect)
                                .layout(Layout::top_down(Align::Min)),
                        );
                        info_ui.set_clip_rect(info_rect.intersect(ui.clip_rect()));
                        info_ui.add(
                            egui::Label::new(
                                RichText::new(&track.title)
                                    .size(13.0)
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
                        let meta = if settings.show_duration {
                            format!("{} · {}", track.artist, format_duration(track.duration_secs))
                        } else {
                            track.artist.clone()
                        };
                        info_ui.add(
                            egui::Label::new(
                                RichText::new(meta)
                                    .size(11.0)
                                    .color(palette.text_secondary),
                            )
                            .truncate()
                            .selectable(false),
                        );

                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            actions.push(TrackListAction::PlayListAt {
                                tracks: visible_paths.to_vec(),
                                index: idx,
                            });
                        }
                        resp.context_menu(|ui| {
                            track_context_menu(
                                ui,
                                palette,
                                track,
                                idx,
                                visible_paths,
                                playlist_idx,
                                playlists,
                                actions,
                            );
                        });
                    }
                });
                ui.add_space(6.0);
            }
        });
}

fn draw_small_cover(
    painter: &egui::Painter,
    palette: &ThemePalette,
    rect: egui::Rect,
    texture: Option<&TextureHandle>,
    hovered: bool,
    is_playing_now: bool,
) {
    let rounding = CornerRadius::same(6);
    if let Some(tex) = texture {
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(tex.id(), rect, uv, Color32::WHITE);
        painter.rect_stroke(
            rect,
            rounding,
            Stroke::new(1.0, palette.border_subtle),
            egui::StrokeKind::Inside,
        );
    } else {
        painter.rect(
            rect,
            rounding,
            palette.bg_surface,
            Stroke::new(1.0, palette.border_subtle),
            egui::StrokeKind::Inside,
        );
        let r = rect.width().min(rect.height()) * 0.28;
        painter.circle_stroke(rect.center(), r, Stroke::new(1.6, palette.text_muted));
        painter.circle_filled(rect.center(), (r * 0.32).max(2.5), palette.accent);
    }

    // Superposición discreta con botón Play/Pausa al pasar el mouse (estilo YouTube Music)
    if hovered || is_playing_now {
        let badge_r = (rect.width() * 0.22).clamp(11.0, 20.0);
        let badge_center = if rect.width() > 80.0 {
            egui::pos2(rect.right() - badge_r - 8.0, rect.bottom() - badge_r - 8.0)
        } else {
            rect.center()
        };
        painter.circle_filled(badge_center, badge_r, palette.accent);
        let icon_rect =
            egui::Rect::from_center_size(badge_center, egui::vec2(badge_r * 1.6, badge_r * 1.6));
        paint_icon(
            painter,
            icon_rect,
            if is_playing_now { Icon::Pause } else { Icon::Play },
            palette.text_on_accent,
        );
    }
}

/// Dibuja el collage 2×2 de carátulas en el encabezado de cada playlist (estilo Spotify / YT Music).
fn draw_playlist_collage(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    textures: &[TextureHandle],
    size: f32,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let rounding = CornerRadius::same(10);
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));

    p.rect(
        rect,
        rounding,
        palette.bg_surface,
        Stroke::new(1.0, palette.border_subtle),
        egui::StrokeKind::Inside,
    );

    if textures.is_empty() {
        p.circle_stroke(
            rect.center(),
            size * 0.28,
            Stroke::new(2.5, palette.text_muted),
        );
        p.circle_filled(rect.center(), size * 0.09, palette.accent);
    } else if textures.len() < 4 {
        p.image(textures[0].id(), rect.shrink(1.0), uv, Color32::WHITE);
    } else {
        let inner = rect.shrink(1.0);
        let mid = inner.center();
        let quads = [
            egui::Rect::from_min_max(inner.min, mid),
            egui::Rect::from_min_max(egui::pos2(mid.x, inner.top()), egui::pos2(inner.right(), mid.y)),
            egui::Rect::from_min_max(egui::pos2(inner.left(), mid.y), egui::pos2(mid.x, inner.bottom())),
            egui::Rect::from_min_max(mid, inner.max),
        ];
        for (quad, tex) in quads.iter().zip(textures.iter()) {
            p.image(tex.id(), *quad, uv, Color32::WHITE);
        }
    }

    p.rect_stroke(
        rect,
        rounding,
        Stroke::new(1.0, palette.border_subtle),
        egui::StrokeKind::Inside,
    );
}

struct ColumnLayout {
    grip_x: Option<(f32, f32)>,
    num_x: (f32, f32),
    cover_x: Option<(f32, f32)>,
    title_x: (f32, f32),
    album_x: Option<(f32, f32)>,
    fmt_x: Option<(f32, f32)>,
    dur_x: Option<(f32, f32)>,
    menu_x: (f32, f32),
}

impl ColumnLayout {
    fn compute(
        total_w: f32,
        show_grip: bool,
        show_cover: bool,
        settings: &LibraryViewSettings,
    ) -> Self {
        let pad_l = 6.0;
        let pad_r = 6.0;
        let gap = 10.0;

        let w_grip = if show_grip { 20.0 } else { 0.0 };
        let w_num = 30.0;
        let w_cover = if show_cover { 42.0 } else { 0.0 };
        let w_fmt = if settings.show_format { 46.0 } else { 0.0 };
        let w_dur = if settings.show_duration { 56.0 } else { 0.0 };
        let w_menu = 34.0;

        let mut gaps_count = 2; // num->title + last->menu
        if show_grip {
            gaps_count += 1;
        }
        if show_cover {
            gaps_count += 1;
        }
        if settings.show_album {
            gaps_count += 1;
        }
        if settings.show_format {
            gaps_count += 1;
        }
        if settings.show_duration {
            gaps_count += 1;
        }

        let fixed = pad_l + w_grip + w_num + w_cover + w_fmt + w_dur + w_menu + pad_r
            + gap * (gaps_count as f32);
        let flex = (total_w - fixed).max(160.0);
        let (w_title, w_album) = if settings.show_album {
            (flex * 0.58, flex * 0.42)
        } else {
            (flex, 0.0)
        };

        let mut x = pad_l;
        let grip_x = if show_grip {
            let r = (x, x + w_grip);
            x += w_grip + gap * 0.5;
            Some(r)
        } else {
            None
        };
        let num_x = (x, x + w_num);
        x += w_num + gap;

        let cover_x = if show_cover {
            let r = (x, x + w_cover);
            x += w_cover + gap;
            Some(r)
        } else {
            None
        };

        let title_x = (x, x + w_title);
        x += w_title + gap;

        let album_x = if settings.show_album {
            let r = (x, x + w_album);
            x += w_album + gap;
            Some(r)
        } else {
            None
        };

        let fmt_x = if settings.show_format {
            let r = (x, x + w_fmt);
            x += w_fmt + gap;
            Some(r)
        } else {
            None
        };

        let dur_x = if settings.show_duration {
            let r = (x, x + w_dur);
            x += w_dur + gap;
            Some(r)
        } else {
            None
        };

        let menu_x = (
            (total_w - pad_r - w_menu).max(x),
            (total_w - pad_r).max(x + 24.0),
        );

        Self {
            grip_x,
            num_x,
            cover_x,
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

    fn grip(&self, row: egui::Rect) -> Option<egui::Rect> {
        self.grip_x.map(|r| Self::slice(row, r))
    }
    fn num(&self, row: egui::Rect) -> egui::Rect {
        Self::slice(row, self.num_x)
    }
    fn cover(&self, row: egui::Rect) -> Option<egui::Rect> {
        self.cover_x.map(|r| Self::slice(row, r))
    }
    fn title(&self, row: egui::Rect) -> egui::Rect {
        Self::slice(row, self.title_x)
    }
    fn album(&self, row: egui::Rect) -> Option<egui::Rect> {
        self.album_x.map(|r| Self::slice(row, r))
    }
    fn fmt(&self, row: egui::Rect) -> Option<egui::Rect> {
        self.fmt_x.map(|r| Self::slice(row, r))
    }
    fn dur(&self, row: egui::Rect) -> Option<egui::Rect> {
        self.dur_x.map(|r| Self::slice(row, r))
    }
    fn menu(&self, row: egui::Rect) -> egui::Rect {
        Self::slice(row, self.menu_x)
    }
}

fn paint_header_cell(
    ui: &egui::Ui,
    palette: &ThemePalette,
    rect: egui::Rect,
    text: &str,
    align: Align,
) {
    let (pos, anchor) = match align {
        Align::Min => (
            egui::pos2(rect.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
        ),
        Align::Center => (rect.center(), egui::Align2::CENTER_CENTER),
        Align::Max => (
            egui::pos2(rect.right(), rect.center().y),
            egui::Align2::RIGHT_CENTER,
        ),
    };
    ui.painter().text(
        pos,
        anchor,
        text,
        egui::FontId::proportional(11.0),
        palette.text_muted,
    );
}

#[allow(clippy::too_many_arguments)]
fn track_context_menu(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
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
                    RichText::new(format!("✓  {}", pl.name)).color(palette.accent)
                } else {
                    RichText::new(&pl.name).color(palette.text_primary)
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
            .button(RichText::new("Quitar de esta playlist").color(palette.danger))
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
    palette: &ThemePalette,
    is_playlist: bool,
    is_scanning: bool,
    actions: &mut Vec<TrackListAction>,
) {
    ui.vertical_centered(|ui| {
        ui.add_space(70.0);
        egui::Frame::NONE
            .fill(palette.bg_surface)
            .stroke(Stroke::new(1.0, palette.border_subtle))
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
                            .color(palette.text_primary),
                    );
                } else if is_playlist {
                    ui.label(
                        RichText::new("Esta playlist está vacía")
                            .size(17.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Andá a tu Biblioteca y usá clic derecho o el botón ••• sobre cualquier canción para agregarla aquí.",
                        )
                        .size(13.0)
                        .color(palette.text_secondary),
                    );
                } else {
                    ui.label(
                        RichText::new("Tu biblioteca está lista para sonar")
                            .size(18.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Elegí una carpeta con archivos MP3, FLAC, WAV, OGG o M4A, o arrastrá archivos directamente a esta ventana.",
                        )
                        .size(13.0)
                        .color(palette.text_secondary),
                    );
                    ui.add_space(16.0);
                    let btn = egui::Button::new(
                        RichText::new("+ Elegir carpeta de música")
                            .size(14.0)
                            .strong()
                            .color(palette.text_on_accent),
                    )
                    .fill(palette.accent)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(8));
                    if ui.add_sized([220.0, 36.0], btn).clicked() {
                        actions.push(TrackListAction::AddFolder);
                    }
                }
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorder_target_math_handles_up_down_and_noop() {
        assert_eq!(compute_reorder_target(2, 2, 5), None);
        assert_eq!(compute_reorder_target(2, 3, 5), None);
        // Mover hacia arriba: elemento 3 antes del hueco 1 -> índice final 1
        assert_eq!(compute_reorder_target(3, 1, 5), Some(1));
        assert_eq!(compute_reorder_target(4, 0, 5), Some(0));
        // Mover hacia abajo: elemento 1 antes del hueco 4 -> índice final 3
        assert_eq!(compute_reorder_target(1, 4, 5), Some(3));
        assert_eq!(compute_reorder_target(0, 5, 5), Some(4));
    }

    #[test]
    fn track_list_renders_all_view_modes() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::default_emerald();
        let mut covers = CoverManager::new(ctx.clone());
        let tracks: Vec<Track> = (0..40)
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

        for mode in [
            LibraryViewMode::List,
            LibraryViewMode::Compact,
            LibraryViewMode::Grid,
        ] {
            let mut search = String::new();
            let mut settings = LibraryViewSettings {
                mode,
                ..Default::default()
            };
            let mut drag = None;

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
                        &palette,
                        "Biblioteca",
                        &refs,
                        None,
                        &[],
                        Some(tracks[0].path.as_path()),
                        true,
                        &mut search,
                        false,
                        &mut settings,
                        &mut covers,
                        &mut drag,
                    );
                });
            });

            let shape_count = output.shapes.len();
            output.textures_delta.clear();
            assert!(
                shape_count > 20,
                "Modo {mode:?} debería pintar múltiples elementos, pero pintó {shape_count}"
            );
        }
    }
}
