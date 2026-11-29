use crate::ui::theme::ThemePalette;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Shape, Stroke, Vec2, pos2};

/// Íconos vectoriales pintados con `egui::Painter` para verse siempre nítidos en Windows
/// (sin depender de fuentes Unicode que puedan mostrar cajas vacías).
#[derive(Clone, Copy)]
pub enum Icon {
    Play,
    Pause,
    Prev,
    Next,
    Shuffle,
    Repeat,
    RepeatOne,
    VolumeHigh,
    VolumeLow,
    VolumeMute,
}

/// Botón circular o plano con ícono vectorial.
pub fn icon_button(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    icon: Icon,
    size: Vec2,
    icon_color: Color32,
    bg_fill: Option<Color32>,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();

        if let Some(fill) = bg_fill {
            let actual_fill = if response.hovered() {
                palette.accent_hover
            } else {
                fill
            };
            painter.circle_filled(rect.center(), rect.width().min(rect.height()) * 0.5, actual_fill);
        } else if response.hovered() {
            painter.rect_filled(rect, CornerRadius::same(8), palette.bg_surface_hover);
        }

        let draw_color = if bg_fill.is_none() && response.hovered() && icon_color == palette.text_muted {
            palette.text_primary
        } else {
            icon_color
        };

        paint_icon(painter, rect, icon, draw_color);
    }

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    response.on_hover_text(tooltip)
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.30;
    let stroke = Stroke::new(1.8, color);

    match icon {
        Icon::Play => {
            let pts = vec![
                pos2(c.x - s * 0.65, c.y - s * 0.85),
                pos2(c.x + s * 0.95, c.y),
                pos2(c.x - s * 0.65, c.y + s * 0.85),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pause => {
            let w = s * 0.45;
            let h = s * 1.5;
            let gap = s * 0.32;
            painter.rect_filled(
                Rect::from_center_size(pos2(c.x - gap - w * 0.5, c.y), Vec2::new(w, h)),
                CornerRadius::same(2),
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(pos2(c.x + gap + w * 0.5, c.y), Vec2::new(w, h)),
                CornerRadius::same(2),
                color,
            );
        }
        Icon::Prev => {
            // Barra vertical izquierda
            painter.rect_filled(
                Rect::from_center_size(pos2(c.x - s * 0.75, c.y), Vec2::new(2.2, s * 1.5)),
                CornerRadius::same(1),
                color,
            );
            // Triángulo apuntando a la izquierda
            let pts = vec![
                pos2(c.x - s * 0.55, c.y),
                pos2(c.x + s * 0.75, c.y - s * 0.75),
                pos2(c.x + s * 0.75, c.y + s * 0.75),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Next => {
            // Triángulo apuntando a la derecha
            let pts = vec![
                pos2(c.x - s * 0.75, c.y - s * 0.75),
                pos2(c.x + s * 0.55, c.y),
                pos2(c.x - s * 0.75, c.y + s * 0.75),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            // Barra vertical derecha
            painter.rect_filled(
                Rect::from_center_size(pos2(c.x + s * 0.75, c.y), Vec2::new(2.2, s * 1.5)),
                CornerRadius::same(1),
                color,
            );
        }
        Icon::Shuffle => {
            let l = c.x - s;
            let r = c.x + s;
            let t = c.y - s * 0.55;
            let b = c.y + s * 0.55;
            painter.line_segment([pos2(l, b), pos2(r, t)], stroke);
            painter.line_segment([pos2(l, t), pos2(r, b)], stroke);
            draw_arrow_head_right(painter, pos2(r, t), s * 0.32, stroke);
            draw_arrow_head_right(painter, pos2(r, b), s * 0.32, stroke);
        }
        Icon::Repeat | Icon::RepeatOne => {
            let l = c.x - s * 0.9;
            let r = c.x + s * 0.9;
            let t = c.y - s * 0.52;
            let b = c.y + s * 0.52;
            // Parte superior -> derecha
            painter.line_segment([pos2(l, c.y), pos2(l, t)], stroke);
            painter.line_segment([pos2(l, t), pos2(r, t)], stroke);
            draw_arrow_head_right(painter, pos2(r, t), s * 0.30, stroke);
            // Parte inferior -> izquierda
            painter.line_segment([pos2(r, c.y), pos2(r, b)], stroke);
            painter.line_segment([pos2(r, b), pos2(l, b)], stroke);
            painter.line_segment([pos2(l, b), pos2(l + s * 0.32, b - s * 0.28)], stroke);
            painter.line_segment([pos2(l, b), pos2(l + s * 0.32, b + s * 0.28)], stroke);

            if matches!(icon, Icon::RepeatOne) {
                painter.text(
                    c,
                    egui::Align2::CENTER_CENTER,
                    "1",
                    egui::FontId::proportional(9.5),
                    color,
                );
            }
        }
        Icon::VolumeHigh | Icon::VolumeLow | Icon::VolumeMute => {
            // Cuerpo del parlante
            let pts = vec![
                pos2(c.x - s * 0.9, c.y - s * 0.38),
                pos2(c.x - s * 0.45, c.y - s * 0.38),
                pos2(c.x + s * 0.05, c.y - s * 0.85),
                pos2(c.x + s * 0.05, c.y + s * 0.85),
                pos2(c.x - s * 0.45, c.y + s * 0.38),
                pos2(c.x - s * 0.9, c.y + s * 0.38),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));

            match icon {
                Icon::VolumeMute => {
                    let x0 = c.x + s * 0.35;
                    let x1 = c.x + s * 0.95;
                    let y0 = c.y - s * 0.35;
                    let y1 = c.y + s * 0.35;
                    painter.line_segment([pos2(x0, y0), pos2(x1, y1)], stroke);
                    painter.line_segment([pos2(x0, y1), pos2(x1, y0)], stroke);
                }
                Icon::VolumeLow => {
                    draw_arc_wave(painter, pos2(c.x + s * 0.25, c.y), s * 0.40, stroke);
                }
                Icon::VolumeHigh => {
                    draw_arc_wave(painter, pos2(c.x + s * 0.22, c.y), s * 0.38, stroke);
                    draw_arc_wave(painter, pos2(c.x + s * 0.35, c.y), s * 0.72, stroke);
                }
                _ => {}
            }
        }
    }
}

fn draw_arrow_head_right(painter: &egui::Painter, tip: Pos2, size: f32, stroke: Stroke) {
    painter.line_segment([tip, pos2(tip.x - size, tip.y - size * 0.85)], stroke);
    painter.line_segment([tip, pos2(tip.x - size, tip.y + size * 0.85)], stroke);
}

fn draw_arc_wave(painter: &egui::Painter, center: Pos2, radius: f32, stroke: Stroke) {
    let steps = 6;
    let start = -0.75_f32;
    let end = 0.75_f32;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let angle = start + (end - start) * t;
            pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect();
    painter.add(Shape::line(pts, stroke));
}
