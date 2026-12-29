use drawio_core::{ArrowHead, ColorScheme, EdgeStyle, ShapeKind, ShapeTemplate};
use egui::{
    epaint::{PathShape, StrokeKind},
    Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, Vec2,
};

/// Crisp procedural vector icons for toolbar buttons (no bitmap assets needed).
#[derive(Debug, Clone, Copy)]
pub enum ToolIcon {
    Select,
    Pan,
    Connect,
    Undo,
    Redo,
    Delete,
    ZoomIn,
    ZoomOut,
    FitPage,
    ToFront,
    ToBack,
    Shadow,
    Grid,
    Sun,
    Moon,
    Sidebar,
    FormatPanel,
    Save,
    Open,
    AddPage,
}

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    tooltip: &str,
    active: bool,
    enabled: bool,
    accent: Color32,
    accent_bg: Color32,
    fg: Color32,
) -> egui::Response {
    let size = Vec2::splat(26.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        let bg = if active {
            accent_bg
        } else if hovered {
            ui.visuals().widgets.hovered.bg_fill
        } else {
            Color32::TRANSPARENT
        };
        let border = if active {
            Stroke::new(1.0, accent)
        } else if hovered {
            Stroke::new(1.0, ui.visuals().widgets.hovered.bg_stroke.color)
        } else {
            Stroke::NONE
        };
        let painter = ui.painter();
        painter.rect(rect, CornerRadius::same(4), bg, border, StrokeKind::Inside);
        let color = if !enabled {
            fg.gamma_multiply(0.35)
        } else if active {
            accent
        } else {
            fg
        };
        draw_tool_icon(painter, rect.shrink(5.5), icon, color);
    }
    response.on_hover_text(tooltip)
}

pub fn draw_tool_icon(painter: &Painter, r: Rect, icon: ToolIcon, color: Color32) {
    let s = Stroke::new(1.45, color);
    let c = r.center();
    let p = |x: f32, y: f32| Pos2::new(r.left() + r.width() * x, r.top() + r.height() * y);

    match icon {
        ToolIcon::Select => {
            let pts = vec![
                p(0.22, 0.10),
                p(0.22, 0.85),
                p(0.42, 0.65),
                p(0.58, 0.90),
                p(0.69, 0.84),
                p(0.54, 0.59),
                p(0.80, 0.56),
            ];
            painter.add(PathShape::convex_polygon(pts, color, Stroke::NONE));
        }
        ToolIcon::Pan => {
            painter.line_segment([p(0.5, 0.08), p(0.5, 0.92)], s);
            painter.line_segment([p(0.08, 0.5), p(0.92, 0.5)], s);
            painter.line_segment([p(0.5, 0.08), p(0.34, 0.24)], s);
            painter.line_segment([p(0.5, 0.08), p(0.66, 0.24)], s);
            painter.line_segment([p(0.5, 0.92), p(0.34, 0.76)], s);
            painter.line_segment([p(0.5, 0.92), p(0.66, 0.76)], s);
            painter.line_segment([p(0.08, 0.5), p(0.24, 0.34)], s);
            painter.line_segment([p(0.08, 0.5), p(0.24, 0.66)], s);
            painter.line_segment([p(0.92, 0.5), p(0.76, 0.34)], s);
            painter.line_segment([p(0.92, 0.5), p(0.76, 0.66)], s);
        }
        ToolIcon::Connect => {
            painter.circle_stroke(p(0.2, 0.78), 2.5, s);
            painter.line_segment([p(0.28, 0.70), p(0.80, 0.18)], s);
            painter.line_segment([p(0.80, 0.18), p(0.52, 0.20)], s);
            painter.line_segment([p(0.80, 0.18), p(0.78, 0.46)], s);
        }
        ToolIcon::Undo => {
            painter.line_segment([p(0.20, 0.40), p(0.66, 0.40)], s);
            painter.line_segment([p(0.66, 0.40), p(0.82, 0.56)], s);
            painter.line_segment([p(0.82, 0.56), p(0.68, 0.78)], s);
            painter.line_segment([p(0.68, 0.78), p(0.45, 0.78)], s);
            painter.line_segment([p(0.20, 0.40), p(0.40, 0.20)], s);
            painter.line_segment([p(0.20, 0.40), p(0.40, 0.60)], s);
        }
        ToolIcon::Redo => {
            painter.line_segment([p(0.80, 0.40), p(0.34, 0.40)], s);
            painter.line_segment([p(0.34, 0.40), p(0.18, 0.56)], s);
            painter.line_segment([p(0.18, 0.56), p(0.32, 0.78)], s);
            painter.line_segment([p(0.32, 0.78), p(0.55, 0.78)], s);
            painter.line_segment([p(0.80, 0.40), p(0.60, 0.20)], s);
            painter.line_segment([p(0.80, 0.40), p(0.60, 0.60)], s);
        }
        ToolIcon::Delete => {
            painter.line_segment([p(0.18, 0.24), p(0.82, 0.24)], s);
            painter.line_segment([p(0.36, 0.14), p(0.64, 0.14)], s);
            painter.rect_stroke(
                Rect::from_min_max(p(0.25, 0.26), p(0.75, 0.88)),
                CornerRadius::same(1),
                s,
                StrokeKind::Middle,
            );
            painter.line_segment([p(0.42, 0.40), p(0.42, 0.74)], s);
            painter.line_segment([p(0.58, 0.40), p(0.58, 0.74)], s);
        }
        ToolIcon::ZoomIn => {
            let lens = p(0.42, 0.42);
            painter.circle_stroke(lens, r.width() * 0.30, s);
            painter.line_segment([p(0.64, 0.64), p(0.90, 0.90)], s);
            painter.line_segment([p(0.29, 0.42), p(0.55, 0.42)], s);
            painter.line_segment([p(0.42, 0.29), p(0.42, 0.55)], s);
        }
        ToolIcon::ZoomOut => {
            let lens = p(0.42, 0.42);
            painter.circle_stroke(lens, r.width() * 0.30, s);
            painter.line_segment([p(0.64, 0.64), p(0.90, 0.90)], s);
            painter.line_segment([p(0.29, 0.42), p(0.55, 0.42)], s);
        }
        ToolIcon::FitPage => {
            let br = r.shrink(0.5);
            let l = br.width() * 0.28;
            // 4 corners
            for (cx, cy, dx, dy) in [
                (br.left(), br.top(), l, l),
                (br.right(), br.top(), -l, l),
                (br.left(), br.bottom(), l, -l),
                (br.right(), br.bottom(), -l, -l),
            ] {
                painter.line_segment([Pos2::new(cx, cy), Pos2::new(cx + dx, cy)], s);
                painter.line_segment([Pos2::new(cx, cy), Pos2::new(cx, cy + dy)], s);
            }
        }
        ToolIcon::ToFront => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.12, 0.36), p(0.64, 0.88)),
                CornerRadius::same(1),
                s,
                StrokeKind::Middle,
            );
            painter.rect_filled(
                Rect::from_min_max(p(0.36, 0.12), p(0.88, 0.64)),
                CornerRadius::same(1),
                color,
            );
        }
        ToolIcon::ToBack => {
            painter.rect_filled(
                Rect::from_min_max(p(0.12, 0.36), p(0.64, 0.88)),
                CornerRadius::same(1),
                color.gamma_multiply(0.55),
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.36, 0.12), p(0.88, 0.64)),
                CornerRadius::same(1),
                s,
                StrokeKind::Middle,
            );
        }
        ToolIcon::Shadow => {
            painter.rect_filled(
                Rect::from_min_max(p(0.28, 0.28), p(0.88, 0.88)),
                CornerRadius::same(2),
                color.gamma_multiply(0.38),
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.12, 0.12), p(0.72, 0.72)),
                CornerRadius::same(2),
                s,
                StrokeKind::Middle,
            );
        }
        ToolIcon::Grid => {
            for t in [0.22, 0.50, 0.78] {
                painter.line_segment([p(t, 0.10), p(t, 0.90)], Stroke::new(1.1, color));
                painter.line_segment([p(0.10, t), p(0.90, t)], Stroke::new(1.1, color));
            }
        }
        ToolIcon::Sun => {
            painter.circle_filled(c, r.width() * 0.22, color);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let a_in = c + Vec2::new(a.cos(), a.sin()) * (r.width() * 0.34);
                let a_out = c + Vec2::new(a.cos(), a.sin()) * (r.width() * 0.48);
                painter.line_segment([a_in, a_out], Stroke::new(1.3, color));
            }
        }
        ToolIcon::Moon => {
            painter.circle_filled(c, r.width() * 0.38, color);
            painter.circle_filled(
                c + Vec2::new(r.width() * 0.18, -r.height() * 0.14),
                r.width() * 0.30,
                painter.ctx().global_style().visuals.panel_fill,
            );
        }
        ToolIcon::Sidebar => {
            painter.rect_stroke(r, CornerRadius::same(2), s, StrokeKind::Middle);
            painter.rect_filled(
                Rect::from_min_max(r.min, Pos2::new(r.left() + r.width() * 0.36, r.bottom())),
                CornerRadius::same(1),
                color.gamma_multiply(0.45),
            );
            painter.line_segment([p(0.36, 0.0), p(0.36, 1.0)], s);
        }
        ToolIcon::FormatPanel => {
            painter.rect_stroke(r, CornerRadius::same(2), s, StrokeKind::Middle);
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(r.left() + r.width() * 0.64, r.top()), r.max),
                CornerRadius::same(1),
                color.gamma_multiply(0.45),
            );
            painter.line_segment([p(0.64, 0.0), p(0.64, 1.0)], s);
        }
        ToolIcon::Save => {
            painter.rect_stroke(r.shrink(0.5), CornerRadius::same(2), s, StrokeKind::Middle);
            painter.rect_filled(
                Rect::from_min_max(p(0.28, 0.12), p(0.72, 0.40)),
                CornerRadius::same(1),
                color,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.25, 0.56), p(0.75, 0.88)),
                CornerRadius::same(1),
                s,
                StrokeKind::Middle,
            );
        }
        ToolIcon::Open => {
            let pts = vec![
                p(0.10, 0.25),
                p(0.40, 0.25),
                p(0.50, 0.36),
                p(0.90, 0.36),
                p(0.90, 0.84),
                p(0.10, 0.84),
            ];
            painter.add(PathShape::closed_line(pts, s));
        }
        ToolIcon::AddPage => {
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.84)], Stroke::new(1.8, color));
            painter.line_segment([p(0.16, 0.50), p(0.84, 0.50)], Stroke::new(1.8, color));
        }
    }
}

/// Draws a crisp live miniature preview of a `ShapeTemplate` inside the left sidebar.
pub fn draw_shape_preview(painter: &Painter, rect: Rect, tpl: &ShapeTemplate, scheme: ColorScheme) {
    let st = drawio_core::CellStyle::parse(tpl.style);
    let fill = if tpl.is_edge || tpl.preview_kind == ShapeKind::Text {
        Color32::TRANSPARENT
    } else if let Some(raw) = st.get("fillColor") {
        drawio_core::Rgba::parse(raw)
            .map(crate::theme::to_color32)
            .unwrap_or_else(|| crate::theme::to_color32(scheme.default_fill()))
    } else {
        crate::theme::to_color32(scheme.default_fill())
    };
    let stroke_c = st
        .get("strokeColor")
        .and_then(drawio_core::Rgba::parse)
        .map(crate::theme::to_color32)
        .unwrap_or_else(|| crate::theme::to_color32(scheme.default_stroke()));
    let stroke = Stroke::new(1.3, stroke_c);

    let pad = 6.0;
    let avail = rect.shrink(pad);
    if tpl.is_edge {
        let a = Pos2::new(avail.left() + 2.0, avail.bottom() - 5.0);
        let b = Pos2::new(avail.right() - 2.0, avail.top() + 5.0);
        let edge_style = st.edge_style();
        let dashed = st.dash_style() != drawio_core::DashStyle::Solid;
        let pts = match edge_style {
            EdgeStyle::Straight => vec![a, b],
            EdgeStyle::Orthogonal => vec![
                Pos2::new(a.x, a.y),
                Pos2::new(avail.center().x, a.y),
                Pos2::new(avail.center().x, b.y),
                Pos2::new(b.x, b.y),
            ],
            EdgeStyle::Curved => {
                let mut v = Vec::new();
                for i in 0..=12 {
                    let t = i as f32 / 12.0;
                    let u = 1.0 - t;
                    let c1 = Pos2::new(avail.center().x, a.y);
                    let c2 = Pos2::new(avail.center().x, b.y);
                    v.push(Pos2::new(
                        u * u * u * a.x
                            + 3.0 * u * u * t * c1.x
                            + 3.0 * u * t * t * c2.x
                            + t * t * t * b.x,
                        u * u * u * a.y
                            + 3.0 * u * u * t * c1.y
                            + 3.0 * u * t * t * c2.y
                            + t * t * t * b.y,
                    ));
                }
                v
            }
        };
        if dashed {
            crate::canvas::draw_dashed_polyline(painter, &pts, stroke, 4.0, 3.0);
        } else {
            painter.add(PathShape::line(pts.clone(), stroke));
        }
        if st.end_arrow() != ArrowHead::None && pts.len() >= 2 {
            let p1 = pts[pts.len() - 2];
            let p2 = pts[pts.len() - 1];
            crate::canvas::draw_arrowhead(
                painter,
                p1,
                p2,
                st.end_arrow(),
                st.end_fill(),
                5.5,
                stroke_c,
                fill,
            );
        }
        if st.start_arrow() != ArrowHead::None && pts.len() >= 2 {
            crate::canvas::draw_arrowhead(
                painter,
                pts[1],
                pts[0],
                st.start_arrow(),
                st.start_fill(),
                5.5,
                stroke_c,
                fill,
            );
        }
        return;
    }

    // Fit aspect ratio cleanly inside preview tile.
    let aspect = (tpl.width / tpl.height.max(1.0)).clamp(0.45, 2.2);
    let mut w = avail.width();
    let mut h = w / aspect;
    if h > avail.height() {
        h = avail.height();
        w = h * aspect;
    }
    let sr = Rect::from_center_size(avail.center(), Vec2::new(w, h));
    if tpl.preview_kind == ShapeKind::Text {
        let label = if tpl.title == "Heading" { "H1" } else { "Text" };
        let fs = if tpl.title == "Heading" { 13.0 } else { 11.0 };
        painter.text(
            sr.center(),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(fs),
            stroke_c,
        );
        return;
    }

    let core_rect = drawio_core::Rect::new(sr.left(), sr.top(), sr.width(), sr.height());
    let rounded = st.is_rounded();
    let sw_hdr = st.swimlane_header_size();
    crate::canvas::draw_shape_geometry(
        painter,
        tpl.preview_kind,
        core_rect,
        fill,
        stroke,
        rounded,
        0.18,
        sw_hdr.min(sr.height() * 0.35),
        drawio_core::DashStyle::Solid,
        scheme,
        false,
        false,
        0.0,
    );
}
