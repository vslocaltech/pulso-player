use crate::ui::theme::{
    self, ThemePalette, best_contrast_text, color_to_hex, contrast_ratio,
};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke};

/// Estado interno del editor de temas personalizados (en vivo).
pub struct ThemeEditorState {
    pub draft: ThemePalette,
    pub previewing: bool,
    pub show_advanced: bool,
}

impl ThemeEditorState {
    pub fn from_palette(base: &ThemePalette) -> Self {
        let mut draft = base.clone();
        if draft.is_builtin {
            draft.name = format!("{} Personalizado", base.name);
            draft.id = "draft".to_string();
            draft.is_builtin = false;
        }
        Self {
            draft,
            previewing: false,
            show_advanced: false,
        }
    }
}

/// Acciones disparadas desde la vista de Apariencia.
pub enum AppearanceAction {
    SelectTheme(String),
    DeleteCustomTheme(String),
    SaveDraftTheme(ThemePalette),
    ImportThemeJson,
    ExportCurrentTheme,
    OpenThemesFolder,
    CancelPreview,
    PreviewChanged,
}

// Swatches rápidos curados para el modo fácil
const QUICK_DARK_BGS: &[(&str, Color32)] = &[
    ("Obsidiana", Color32::from_rgb(13, 15, 20)),
    ("AMOLED", Color32::from_rgb(0, 0, 0)),
    ("Índigo", Color32::from_rgb(15, 14, 26)),
    ("Carbón", Color32::from_rgb(22, 19, 17)),
    ("Pizarra", Color32::from_rgb(32, 37, 46)),
    ("Bosque", Color32::from_rgb(11, 20, 17)),
];

const QUICK_LIGHT_BGS: &[(&str, Color32)] = &[
    ("Nube", Color32::from_rgb(242, 245, 249)),
    ("Papel", Color32::from_rgb(248, 245, 238)),
    ("Hielo", Color32::from_rgb(236, 242, 248)),
    ("Lavanda", Color32::from_rgb(244, 241, 250)),
];

const QUICK_ACCENTS: &[(&str, Color32)] = &[
    ("Esmeralda", Color32::from_rgb(32, 212, 142)),
    ("Cian", Color32::from_rgb(56, 189, 248)),
    ("Violeta", Color32::from_rgb(155, 114, 255)),
    ("Rosa", Color32::from_rgb(247, 118, 142)),
    ("Ámbar", Color32::from_rgb(245, 165, 36)),
    ("Coral", Color32::from_rgb(249, 115, 22)),
    ("Lima", Color32::from_rgb(132, 204, 22)),
    ("Azul", Color32::from_rgb(59, 130, 246)),
];

pub fn show_appearance_view(
    ui: &mut egui::Ui,
    active_palette: &ThemePalette,
    builtin: &[ThemePalette],
    custom: &[ThemePalette],
    editor: &mut ThemeEditorState,
) -> Vec<AppearanceAction> {
    let mut actions = Vec::new();

    // Cabecera de vista + botones rápidos de archivos JSON
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Apariencia y Temas")
                    .size(24.0)
                    .strong()
                    .color(active_palette.text_primary),
            );
            ui.label(
                RichText::new(
                    "Hacé clic en cualquier tema para aplicarlo al instante, creá el tuyo o compartilo en .json.",
                )
                .size(12.5)
                .color(active_palette.text_muted),
            );
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .button("Abrir carpeta")
                .on_hover_text("Abrir la carpeta themes/ en el Explorador de Windows")
                .clicked()
            {
                actions.push(AppearanceAction::OpenThemesFolder);
            }
            if ui
                .button("Exportar .json")
                .on_hover_text("Guardar el tema actual en un archivo .json compartible")
                .clicked()
            {
                actions.push(AppearanceAction::ExportCurrentTheme);
            }
            if ui
                .button("Importar .json")
                .on_hover_text("Cargar un archivo de tema .json (también podés arrastrarlo a la ventana)")
                .clicked()
            {
                actions.push(AppearanceAction::ImportThemeJson);
            }
        });
    });

    ui.add_space(12.0);

    egui::ScrollArea::vertical()
        .id_salt("appearance_view_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // 1. GALERÍA DE TEMAS INTEGRADOS
            section_heading(ui, active_palette, "TEMAS PREDEFINIDOS", "Cambio instantáneo con contraste garantizado");
            ui.add_space(8.0);
            show_theme_card_grid(ui, active_palette, builtin, false, editor.previewing, &mut actions);

            ui.add_space(18.0);

            // 2. TEMAS PERSONALIZADOS (.json en themes/)
            section_heading(
                ui,
                active_palette,
                "TUS TEMAS PERSONALIZADOS",
                "Guardados en themes/*.json — podés compartirlos o editarlos",
            );
            ui.add_space(8.0);
            if custom.is_empty() {
                egui::Frame::NONE
                    .fill(active_palette.bg_surface)
                    .stroke(Stroke::new(1.0, active_palette.border_subtle))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(
                                "Todavía no guardaste temas propios. Creá uno abajo eligiendo solo 2 colores o importá un archivo .json.",
                            )
                            .size(12.5)
                            .color(active_palette.text_secondary),
                        );
                    });
            } else {
                show_theme_card_grid(
                    ui,
                    active_palette,
                    custom,
                    true,
                    editor.previewing,
                    &mut actions,
                );
            }

            ui.add_space(22.0);
            ui.separator();
            ui.add_space(14.0);

            // 3. CREADOR DE TEMAS PROPIO (MODO FÁCIL + AJUSTE FINO OPCIONAL)
            show_theme_creator(ui, active_palette, editor, &mut actions);
            ui.add_space(18.0);
        });

    actions
}

fn section_heading(ui: &mut egui::Ui, palette: &ThemePalette, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .size(11.0)
                .strong()
                .color(palette.text_muted),
        );
        ui.label(RichText::new("·").size(11.0).color(palette.text_muted));
        ui.label(RichText::new(subtitle).size(11.5).color(palette.text_muted));
    });
}

fn show_theme_card_grid(
    ui: &mut egui::Ui,
    active_palette: &ThemePalette,
    themes: &[ThemePalette],
    allow_delete: bool,
    previewing_draft: bool,
    actions: &mut Vec<AppearanceAction>,
) {
    let avail_w = ui.available_width().max(240.0);
    let card_w = 176.0;
    let card_h = 104.0;
    let gap = 12.0;
    let cols = ((avail_w + gap) / (card_w + gap)).floor().max(1.0) as usize;

    for row in themes.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for theme_item in row {
                let is_active = !previewing_draft && active_palette.id == theme_item.id;
                let (clicked, delete_clicked) = draw_theme_card(
                    ui,
                    active_palette,
                    theme_item,
                    egui::vec2(card_w, card_h),
                    is_active,
                    allow_delete,
                );
                if delete_clicked {
                    actions.push(AppearanceAction::DeleteCustomTheme(theme_item.id.clone()));
                } else if clicked {
                    actions.push(AppearanceAction::SelectTheme(theme_item.id.clone()));
                }
            }
        });
        ui.add_space(gap);
    }
}

/// Dibuja una tarjeta con miniatura real de la app (sidebar + filas + barra inferior)
/// para que el usuario vea exactamente cómo luce el tema antes de hacer clic.
fn draw_theme_card(
    ui: &mut egui::Ui,
    ui_palette: &ThemePalette,
    card_theme: &ThemePalette,
    size: egui::Vec2,
    is_active: bool,
    allow_delete: bool,
) -> (bool, bool) {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let mut delete_clicked = false;

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let border = if is_active {
            Stroke::new(2.0, ui_palette.accent)
        } else if response.hovered() {
            Stroke::new(1.5, ui_palette.text_secondary)
        } else {
            Stroke::new(1.0, ui_palette.border_subtle)
        };

        p.rect(
            rect,
            CornerRadius::same(10),
            ui_palette.bg_surface,
            border,
            egui::StrokeKind::Inside,
        );

        // Miniatura interactiva de la interfaz (arriba)
        let preview_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 8.0, rect.top() + 8.0),
            egui::pos2(rect.right() - 8.0, rect.bottom() - 32.0),
        );
        p.rect(
            preview_rect,
            CornerRadius::same(6),
            card_theme.bg_canvas,
            Stroke::new(1.0, card_theme.border_subtle),
            egui::StrokeKind::Inside,
        );

        // Mini barra inferior
        let mini_bar = egui::Rect::from_min_max(
            egui::pos2(preview_rect.left() + 1.0, preview_rect.bottom() - 12.0),
            egui::pos2(preview_rect.right() - 1.0, preview_rect.bottom() - 1.0),
        );
        p.rect_filled(mini_bar, CornerRadius::same(3), card_theme.bg_player_bar);
        // Mini botón Play
        p.circle_filled(mini_bar.center(), 3.8, card_theme.accent);

        // Mini sidebar izquierda
        let mini_side = egui::Rect::from_min_max(
            egui::pos2(preview_rect.left() + 1.0, preview_rect.top() + 1.0),
            egui::pos2(preview_rect.left() + 38.0, mini_bar.top()),
        );
        p.rect_filled(mini_side, CornerRadius::same(3), card_theme.bg_sidebar);
        // Mini ítem activo en sidebar
        let mini_nav = egui::Rect::from_min_max(
            egui::pos2(mini_side.left() + 5.0, mini_side.top() + 8.0),
            egui::pos2(mini_side.right() - 5.0, mini_side.top() + 16.0),
        );
        p.rect_filled(mini_nav, CornerRadius::same(3), card_theme.accent_soft);
        p.rect_stroke(
            mini_nav,
            CornerRadius::same(3),
            Stroke::new(0.8, card_theme.accent),
            egui::StrokeKind::Inside,
        );

        // Mini filas en el centro
        let content_x0 = mini_side.right() + 7.0;
        let content_x1 = preview_rect.right() - 8.0;
        for (idx, y_off) in [8.0_f32, 20.0, 32.0].iter().enumerate() {
            let row_r = egui::Rect::from_min_max(
                egui::pos2(content_x0, preview_rect.top() + y_off),
                egui::pos2(content_x1, preview_rect.top() + y_off + 7.0),
            );
            let fill = if idx == 0 {
                card_theme.accent_soft
            } else {
                card_theme.bg_surface
            };
            p.rect_filled(row_r, CornerRadius::same(2), fill);
            // Mini línea de texto
            let line_r = egui::Rect::from_min_max(
                egui::pos2(row_r.left() + 4.0, row_r.center().y - 1.2),
                egui::pos2(
                    (row_r.left() + 48.0 - (idx as f32) * 8.0).min(row_r.right() - 6.0),
                    row_r.center().y + 1.2,
                ),
            );
            let line_col = if idx == 0 {
                card_theme.accent
            } else {
                card_theme.text_secondary
            };
            p.rect_filled(line_r, CornerRadius::same(1), line_col);
        }

        // Pie de tarjeta: nombre + indicador activo o muestra de acento
        let footer_y = rect.bottom() - 16.0;
        let name_clip = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 10.0, rect.bottom() - 28.0),
            egui::pos2(rect.right() - 32.0, rect.bottom() - 4.0),
        );
        p.with_clip_rect(name_clip).text(
            egui::pos2(rect.left() + 10.0, footer_y),
            egui::Align2::LEFT_CENTER,
            &card_theme.name,
            egui::FontId::proportional(12.5),
            if is_active {
                ui_palette.accent
            } else {
                ui_palette.text_primary
            },
        );

        if is_active {
            p.text(
                egui::pos2(rect.right() - 12.0, footer_y),
                egui::Align2::RIGHT_CENTER,
                "✓",
                egui::FontId::proportional(13.0),
                ui_palette.accent,
            );
        } else if !allow_delete {
            p.circle_filled(egui::pos2(rect.right() - 14.0, footer_y), 4.5, card_theme.accent);
        }
    }

    if allow_delete && !is_active {
        let del_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 14.0, rect.bottom() - 16.0),
            egui::vec2(20.0, 20.0),
        );
        let del_resp = ui.interact(
            del_rect,
            ui.scope_id().with(("del_theme", &card_theme.id)),
            egui::Sense::click(),
        );
        ui.painter().text(
            del_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            egui::FontId::proportional(14.0),
            if del_resp.hovered() {
                ui_palette.danger
            } else {
                ui_palette.text_muted
            },
        );
        if del_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if del_resp.clicked() {
            delete_clicked = true;
        }
    }

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    (response.clicked() && !delete_clicked, delete_clicked)
}

fn show_theme_creator(
    ui: &mut egui::Ui,
    active_palette: &ThemePalette,
    editor: &mut ThemeEditorState,
    actions: &mut Vec<AppearanceAction>,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Crear tema propio")
                    .size(18.0)
                    .strong()
                    .color(active_palette.text_primary),
            );
            ui.label(
                RichText::new(
                    "Elegí un fondo y un color de acento: Pulso calcula el resto de la paleta en vivo cuidando el contraste.",
                )
                .size(12.0)
                .color(active_palette.text_muted),
            );
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let can_save = !editor.draft.name.trim().is_empty();
            let save_btn = egui::Button::new(
                RichText::new("Guardar tema")
                    .size(13.0)
                    .strong()
                    .color(if can_save {
                        active_palette.text_on_accent
                    } else {
                        active_palette.text_muted
                    }),
            )
            .fill(if can_save {
                active_palette.accent
            } else {
                active_palette.accent_muted
            })
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8));

            if ui.add_enabled(can_save, save_btn).clicked() {
                actions.push(AppearanceAction::SaveDraftTheme(editor.draft.clone()));
            }

            if editor.previewing
                && ui
                    .button("Descartar vista previa")
                    .on_hover_text("Volver al tema guardado anteriormente")
                    .clicked()
            {
                actions.push(AppearanceAction::CancelPreview);
            }
        });
    });

    ui.add_space(10.0);

    egui::Frame::NONE
        .fill(active_palette.bg_surface)
        .stroke(Stroke::new(1.0, active_palette.border_subtle))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut changed = false;

            // Fila 1: Nombre + Modo base (Oscuro / Claro)
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Nombre:")
                        .size(13.0)
                        .color(active_palette.text_secondary),
                );
                ui.add_sized(
                    [220.0, 30.0],
                    egui::TextEdit::singleline(&mut editor.draft.name)
                        .hint_text("Ej: Mi Cyberpunk")
                        .margin(egui::Margin::symmetric(10, 6)),
                );

                ui.add_space(16.0);
                ui.label(
                    RichText::new("Base:")
                        .size(13.0)
                        .color(active_palette.text_secondary),
                );

                let dark_selected = !editor.draft.is_light;
                if mode_pill(ui, active_palette, "Oscuro", dark_selected) && editor.draft.is_light {
                    let bg = Color32::from_rgb(13, 15, 20);
                    let accent = editor.draft.accent;
                    let name = editor.draft.name.clone();
                    editor.draft =
                        ThemePalette::derive_from_seeds("draft", name, bg, accent, false, false);
                    changed = true;
                }
                if mode_pill(ui, active_palette, "Claro", !dark_selected) && !editor.draft.is_light
                {
                    let bg = Color32::from_rgb(242, 245, 249);
                    let accent = editor.draft.accent;
                    let name = editor.draft.name.clone();
                    editor.draft =
                        ThemePalette::derive_from_seeds("draft", name, bg, accent, true, false);
                    changed = true;
                }
            });

            ui.add_space(14.0);

            // Fila 2: Selector de color de fondo + swatches rápidos
            ui.horizontal(|ui| {
                ui.add_sized(
                    [115.0, 24.0],
                    egui::Label::new(
                        RichText::new("Color de fondo")
                            .size(13.0)
                            .color(active_palette.text_primary),
                    ),
                );
                let mut bg = editor.draft.bg_canvas;
                if ui.color_edit_button_srgba(&mut bg).changed() {
                    let is_light = theme::relative_luminance(bg) > 0.45;
                    let accent = editor.draft.accent;
                    let name = editor.draft.name.clone();
                    editor.draft =
                        ThemePalette::derive_from_seeds("draft", name, bg, accent, is_light, false);
                    changed = true;
                }
                ui.label(
                    RichText::new(color_to_hex(editor.draft.bg_canvas))
                        .size(11.5)
                        .monospace()
                        .color(active_palette.text_muted),
                );
                ui.add_space(10.0);

                let swatches = if editor.draft.is_light {
                    QUICK_LIGHT_BGS
                } else {
                    QUICK_DARK_BGS
                };
                for &(label, col) in swatches {
                    if color_swatch(
                        ui,
                        active_palette,
                        col,
                        editor.draft.bg_canvas == col,
                        label,
                    ) {
                        let accent = editor.draft.accent;
                        let name = editor.draft.name.clone();
                        let is_light = editor.draft.is_light;
                        editor.draft = ThemePalette::derive_from_seeds(
                            "draft", name, col, accent, is_light, false,
                        );
                        changed = true;
                    }
                }
            });

            ui.add_space(10.0);

            // Fila 3: Selector de color de acento + swatches rápidos
            ui.horizontal(|ui| {
                ui.add_sized(
                    [115.0, 24.0],
                    egui::Label::new(
                        RichText::new("Color de acento")
                            .size(13.0)
                            .color(active_palette.text_primary),
                    ),
                );
                let mut acc = editor.draft.accent;
                if ui.color_edit_button_srgba(&mut acc).changed() {
                    editor.draft.accent = acc;
                    editor.draft.recompute_accent_tokens();
                    changed = true;
                }
                ui.label(
                    RichText::new(color_to_hex(editor.draft.accent))
                        .size(11.5)
                        .monospace()
                        .color(active_palette.text_muted),
                );
                ui.add_space(10.0);

                for &(label, col) in QUICK_ACCENTS {
                    if color_swatch(ui, active_palette, col, editor.draft.accent == col, label) {
                        editor.draft.accent = col;
                        editor.draft.recompute_accent_tokens();
                        changed = true;
                    }
                }
            });

            ui.add_space(12.0);

            // Indicador de contraste WCAG en tiempo real + botón de ajuste fino
            let text_ratio = contrast_ratio(editor.draft.bg_canvas, editor.draft.text_primary);
            let contrast_ok = text_ratio >= 4.5;

            ui.horizontal(|ui| {
                let badge_color = if contrast_ok {
                    active_palette.accent
                } else {
                    active_palette.danger
                };
                let status = if contrast_ok {
                    format!("Contraste texto/fondo: {text_ratio:.1}:1  (Óptimo WCAG)")
                } else {
                    format!("Contraste bajo: {text_ratio:.1}:1  (recomendado ≥ 4.5:1)")
                };
                ui.label(RichText::new(status).size(12.0).color(badge_color));

                if !contrast_ok
                    && ui
                        .small_button("Corregir automáticamente")
                        .clicked()
                {
                    editor.draft.text_primary = best_contrast_text(editor.draft.bg_canvas);
                    changed = true;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let toggle_label = if editor.show_advanced {
                        "Ocultar ajuste fino ▲"
                    } else {
                        "Ajuste fino (avanzado) ▼"
                    };
                    if ui.button(RichText::new(toggle_label).size(12.0)).clicked() {
                        editor.show_advanced = !editor.show_advanced;
                    }
                });
            });

            // Acordeón colapsable de ajuste fino para usuarios avanzados
            if editor.show_advanced {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);

                egui::Grid::new("advanced_theme_tokens")
                    .num_columns(4)
                    .spacing([18.0, 8.0])
                    .show(ui, |ui| {
                        changed |= token_picker(
                            ui,
                            active_palette,
                            "Barra lateral",
                            &mut editor.draft.bg_sidebar,
                        );
                        changed |= token_picker(
                            ui,
                            active_palette,
                            "Tarjetas / Inputs",
                            &mut editor.draft.bg_surface,
                        );
                        ui.end_row();

                        changed |= token_picker(
                            ui,
                            active_palette,
                            "Hover de filas",
                            &mut editor.draft.bg_surface_hover,
                        );
                        changed |= token_picker(
                            ui,
                            active_palette,
                            "Barra reproductor",
                            &mut editor.draft.bg_player_bar,
                        );
                        ui.end_row();

                        changed |= token_picker(
                            ui,
                            active_palette,
                            "Bordes sutiles",
                            &mut editor.draft.border_subtle,
                        );
                        changed |= token_picker(
                            ui,
                            active_palette,
                            "Filas alternas",
                            &mut editor.draft.bg_row_alt,
                        );
                        ui.end_row();

                        changed |= token_picker(
                            ui,
                            active_palette,
                            "Texto principal",
                            &mut editor.draft.text_primary,
                        );
                        changed |= token_picker(
                            ui,
                            active_palette,
                            "Texto secundario",
                            &mut editor.draft.text_secondary,
                        );
                        ui.end_row();
                    });
            }

            if changed {
                editor.previewing = true;
                actions.push(AppearanceAction::PreviewChanged);
            }
        });
}

fn token_picker(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    label: &str,
    color: &mut Color32,
) -> bool {
    ui.label(RichText::new(label).size(12.0).color(palette.text_secondary));
    ui.horizontal(|ui| {
        let changed = ui.color_edit_button_srgba(color).changed();
        ui.label(
            RichText::new(color_to_hex(*color))
                .size(11.0)
                .monospace()
                .color(palette.text_muted),
        );
        changed
    })
    .inner
}

fn mode_pill(ui: &mut egui::Ui, palette: &ThemePalette, label: &str, selected: bool) -> bool {
    let btn = egui::Button::new(
        RichText::new(label)
            .size(12.5)
            .color(if selected {
                palette.text_on_accent
            } else {
                palette.text_secondary
            }),
    )
    .fill(if selected {
        palette.accent
    } else {
        palette.bg_canvas
    })
    .stroke(Stroke::new(
        1.0,
        if selected {
            palette.accent
        } else {
            palette.border_subtle
        },
    ))
    .corner_radius(CornerRadius::same(14));

    ui.add_sized([74.0, 28.0], btn).clicked()
}

fn color_swatch(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    color: Color32,
    selected: bool,
    tooltip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
    let p = ui.painter();
    p.circle_filled(rect.center(), 9.0, color);
    let ring = if selected {
        Stroke::new(2.0, palette.text_primary)
    } else if resp.hovered() {
        Stroke::new(1.5, palette.text_secondary)
    } else {
        Stroke::new(1.0, palette.border_subtle)
    };
    p.circle_stroke(rect.center(), 10.0, ring);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_view_renders_preset_cards_and_creator() {
        let ctx = egui::Context::default();
        let presets = theme::builtin_themes();
        let active = presets[0].clone();
        let mut editor = ThemeEditorState::from_palette(&active);
        editor.show_advanced = true;

        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 680.0),
            )),
            ..Default::default()
        };

        let mut output = ctx.run_ui(raw_input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = show_appearance_view(ui, &active, &presets, &[], &mut editor);
            });
        });

        let shapes = output.shapes.len();
        output.textures_delta.clear();
        assert!(shapes > 40, "Se esperaban las tarjetas de temas y controles, pero hubo {shapes}");
    }
}
