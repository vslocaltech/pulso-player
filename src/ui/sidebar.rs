use crate::models::Playlist;
use crate::ui::theme;
use eframe::egui::{self, CornerRadius, RichText, Stroke};
use std::path::PathBuf;

/// Vistas principales navegables desde la barra lateral.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActiveView {
    Library,
    Queue,
    Playlist(usize),
}

/// Acciones disparadas desde la barra lateral hacia el estado principal.
pub enum SidebarAction {
    SelectView(ActiveView),
    AddFolder,
    RemoveFolder(usize),
    RescanLibrary,
    CreatePlaylist(String),
    DeletePlaylist(usize),
}

#[allow(clippy::too_many_arguments)]
pub fn show_sidebar(
    ui: &mut egui::Ui,
    active_view: &ActiveView,
    total_tracks: usize,
    queue_len: usize,
    folders: &[PathBuf],
    playlists: &[Playlist],
    new_playlist_name: &mut String,
    is_scanning: bool,
) -> Vec<SidebarAction> {
    let mut actions = Vec::new();

    ui.add_space(6.0);

    // Cabecera de marca
    ui.horizontal(|ui| {
        let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(dot_rect.center(), 5.0, theme::ACCENT);
        ui.label(
            RichText::new("PULSO")
                .size(18.0)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.label(RichText::new("RUST").size(10.0).color(theme::ACCENT));
    });
    ui.label(
        RichText::new("Reproductor de música local")
            .size(11.5)
            .color(theme::TEXT_MUTED),
    );

    ui.add_space(14.0);

    // Navegación principal
    ui.label(
        RichText::new("NAVEGACIÓN")
            .size(10.5)
            .strong()
            .color(theme::TEXT_MUTED),
    );
    ui.add_space(4.0);

    if nav_item(
        ui,
        "Biblioteca",
        Some(total_tracks),
        *active_view == ActiveView::Library,
    ) {
        actions.push(SidebarAction::SelectView(ActiveView::Library));
    }

    if nav_item(
        ui,
        "Cola de reproducción",
        Some(queue_len),
        *active_view == ActiveView::Queue,
    ) {
        actions.push(SidebarAction::SelectView(ActiveView::Queue));
    }

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(10.0);

    // Sección de Playlists
    ui.label(
        RichText::new("PLAYLISTS")
            .size(10.5)
            .strong()
            .color(theme::TEXT_MUTED),
    );
    ui.add_space(6.0);

    // Input rápido para crear playlist
    ui.horizontal(|ui| {
        let input_w = (ui.available_width() - 36.0).max(80.0);
        let resp = ui.add_sized(
            [input_w, 28.0],
            egui::TextEdit::singleline(new_playlist_name)
                .hint_text("Nueva playlist...")
                .margin(egui::Margin::symmetric(8, 5)),
        );
        let submit_enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let click_add = ui
            .add_sized([28.0, 28.0], egui::Button::new("+"))
            .on_hover_text("Crear playlist")
            .clicked();

        if submit_enter || click_add {
            let trimmed = new_playlist_name.trim().to_string();
            if !trimmed.is_empty() {
                actions.push(SidebarAction::CreatePlaylist(trimmed));
                new_playlist_name.clear();
            }
        }
    });

    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .id_salt("sidebar_playlists_scroll")
        .max_height(190.0)
        .show(ui, |ui| {
            if playlists.is_empty() {
                ui.label(
                    RichText::new("Todavía no creaste playlists.")
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            } else {
                for (idx, pl) in playlists.iter().enumerate() {
                    let selected = *active_view == ActiveView::Playlist(idx);
                    ui.horizontal(|ui| {
                        let main_w = (ui.available_width() - 28.0).max(60.0);
                        ui.allocate_ui(egui::vec2(main_w, 32.0), |ui| {
                            if nav_item(ui, &pl.name, Some(pl.tracks.len()), selected) {
                                actions.push(SidebarAction::SelectView(ActiveView::Playlist(idx)));
                            }
                        });
                        if ui
                            .add_sized(
                                [22.0, 22.0],
                                egui::Button::new(RichText::new("×").color(theme::TEXT_MUTED))
                                    .frame(false),
                            )
                            .on_hover_text("Eliminar playlist")
                            .clicked()
                        {
                            actions.push(SidebarAction::DeletePlaylist(idx));
                        }
                    });
                }
            }
        });

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(10.0);

    // Sección de Carpetas de música
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("CARPETAS")
                .size(10.5)
                .strong()
                .color(theme::TEXT_MUTED),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let scan_label = if is_scanning {
                "Escaneando..."
            } else {
                "Reescanear"
            };
            if ui
                .add_enabled(
                    !is_scanning && !folders.is_empty(),
                    egui::Button::new(RichText::new(scan_label).size(11.0)),
                )
                .clicked()
            {
                actions.push(SidebarAction::RescanLibrary);
            }
        });
    });

    ui.add_space(6.0);

    if ui
        .add_sized(
            [ui.available_width(), 30.0],
            egui::Button::new(RichText::new("+ Agregar carpeta").color(theme::ACCENT)),
        )
        .clicked()
    {
        actions.push(SidebarAction::AddFolder);
    }

    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .id_salt("sidebar_folders_scroll")
        .show(ui, |ui| {
            if folders.is_empty() {
                ui.label(
                    RichText::new("Sin carpetas agregadas.")
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            } else {
                for (idx, folder) in folders.iter().enumerate() {
                    let display_name = folder
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(str::to_string)
                        .unwrap_or_else(|| folder.display().to_string());

                    ui.horizontal(|ui| {
                        let text_w = (ui.available_width() - 26.0).max(50.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(text_w, 22.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(text_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(display_name)
                                            .size(12.0)
                                            .color(theme::TEXT_SECONDARY),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(folder.display().to_string());
                            },
                        );

                        if ui
                            .add_sized(
                                [20.0, 20.0],
                                egui::Button::new(RichText::new("×").color(theme::TEXT_MUTED))
                                    .frame(false),
                            )
                            .on_hover_text("Quitar carpeta")
                            .clicked()
                        {
                            actions.push(SidebarAction::RemoveFolder(idx));
                        }
                    });
                }
            }
        });

    actions
}

fn nav_item(ui: &mut egui::Ui, label: &str, count: Option<usize>, selected: bool) -> bool {
    let desired_size = egui::vec2(ui.available_width(), 32.0);
    let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let bg = if selected {
            theme::ACCENT_SOFT
        } else if response.hovered() {
            theme::BG_SURFACE_HOVER
        } else {
            egui::Color32::TRANSPARENT
        };

        let border = if selected {
            Stroke::new(1.0, theme::ACCENT)
        } else {
            Stroke::NONE
        };

        ui.painter().rect(
            rect,
            CornerRadius::same(8),
            bg,
            border,
            egui::StrokeKind::Inside,
        );

        let text_color = if selected || response.hovered() {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        };

        // Recorta el texto de la etiqueta para que nunca pise el contador de la derecha.
        let count_reserve = if count.is_some() { 38.0 } else { 10.0 };
        let label_clip = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 10.0, rect.top()),
            egui::pos2((rect.right() - count_reserve).max(rect.left() + 10.0), rect.bottom()),
        );
        ui.painter().with_clip_rect(label_clip).text(
            egui::pos2(rect.left() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.5),
            text_color,
        );

        if let Some(n) = count {
            ui.painter().text(
                egui::pos2(rect.right() - 10.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                n.to_string(),
                egui::FontId::proportional(11.5),
                if selected {
                    theme::ACCENT
                } else {
                    theme::TEXT_MUTED
                },
            );
        }
    }

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    response.clicked()
}
