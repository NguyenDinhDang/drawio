use std::fmt::Write as _;

use crate::codec::{fmt_num, xml_escape_attr, xml_escape_text};
use crate::color::{ColorScheme, Rgba};
use crate::model::{
    ArrowHead, Cell, CellKind, DashStyle, GraphModel, HAlign, Point, Rect, ShapeKind, VAlign,
};
use crate::routing::{cell_abs_rect, polyline_midpoint, route_edge};

/// Exports a `GraphModel` to standalone, standards-compliant SVG.
pub fn export_svg(model: &GraphModel, scheme: ColorScheme, padding: f32) -> String {
    let bounds = model.drawable_bounds().unwrap_or(Rect::new(0.0, 0.0, 400.0, 300.0));
    let view = bounds.expand(padding.max(12.0));
    let width = view.w.max(1.0);
    let height = view.h.max(1.0);

    let bg = model
        .background
        .as_deref()
        .and_then(Rgba::parse)
        .unwrap_or_else(|| scheme.default_paper_bg());

    let mut defs = String::new();
    let mut body = String::new();
    defs.push_str(
        "    <filter id=\"ds\" x=\"-15%\" y=\"-15%\" width=\"135%\" height=\"140%\">\n\
         \x20     <feDropShadow dx=\"2\" dy=\"3\" stdDeviation=\"2.2\" flood-color=\"#000000\" flood-opacity=\"0.22\"/>\n\
         \x20   </filter>\n",
    );

    let mut grad_idx = 0usize;
    let mut marker_idx = 0usize;

    for cell in &model.cells {
        if !cell.visible || !cell.is_drawable() {
            continue;
        }
        match cell.kind {
            CellKind::Vertex => {
                if let Some(rect) = cell_abs_rect(model, &cell.id) {
                    emit_vertex_svg(cell, rect, scheme, &mut defs, &mut body, &mut grad_idx);
                }
            }
            CellKind::Edge => {
                emit_edge_svg(model, cell, scheme, &mut defs, &mut body, &mut marker_idx);
            }
            _ => {}
        }
    }

    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\">",
        fmt_num(width),
        fmt_num(height),
        fmt_num(view.x),
        fmt_num(view.y),
        fmt_num(width),
        fmt_num(height)
    );
    let _ = writeln!(svg, "  <defs>\n{defs}  </defs>");
    let _ = writeln!(
        svg,
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
        fmt_num(view.x),
        fmt_num(view.y),
        fmt_num(width),
        fmt_num(height),
        bg.to_svg_color()
    );
    svg.push_str(&body);
    svg.push_str("</svg>\n");
    svg
}

/// Renders a `GraphModel` to anti-aliased RGBA PNG bytes via `resvg` + `tiny-skia`.
pub fn export_png(
    model: &GraphModel,
    scheme: ColorScheme,
    scale: f32,
    padding: f32,
) -> Result<Vec<u8>, String> {
    let svg = export_svg(model, scheme, padding);
    let mut opt = resvg::usvg::Options::default();
    opt.font_family = "Noto Sans".to_string();
    let font_resolver = resvg::usvg::FontdbResolver::system();
    let resolvers = resvg::usvg::Resolvers {
        font: &font_resolver,
        ..resvg::usvg::Resolvers::default()
    };

    let tree = resvg::usvg::Tree::from_str(&svg, &opt, &resolvers)
        .map_err(|e| format!("Failed to parse generated SVG: {e}"))?;

    let scale = scale.clamp(0.5, 4.0);
    let size = tree.size();
    let px_w = (size.width() * scale).ceil().max(1.0) as u32;
    let px_h = (size.height() * scale).ceil().max(1.0) as u32;

    let mut pixmap = resvg::tiny_skia::Pixmap::new(px_w, px_h)
        .ok_or_else(|| "Failed to allocate PNG pixel buffer".to_string())?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    pixmap
        .encode_png()
        .map_err(|e| format!("Failed to encode PNG: {e}"))
}

fn dash_attr(dash: DashStyle, sw: f32) -> String {
    match dash {
        DashStyle::Solid => String::new(),
        DashStyle::Dashed => format!(" stroke-dasharray=\"{} {}\"", fmt_num(sw * 5.0), fmt_num(sw * 3.0)),
        DashStyle::Dotted => format!(" stroke-dasharray=\"{} {}\"", fmt_num(sw.max(1.5)), fmt_num(sw * 3.0)),
    }
}

fn emit_vertex_svg(
    cell: &Cell,
    r: Rect,
    scheme: ColorScheme,
    defs: &mut String,
    body: &mut String,
    grad_idx: &mut usize,
) {
    let st = &cell.style;
    let kind = st.shape_kind();
    let opacity = st.opacity();
    let sw = st.stroke_width();
    let stroke_c = st.resolve_stroke_opt(scheme);
    let fill_c = st.resolve_fill_opt(scheme);
    let grad_c = st.get("gradientColor").and_then(|s| scheme.resolve_optional(Some(s)));

    let fill_attr = if let (Some(fc), Some(gc)) = (fill_c, grad_c) {
        let gid = format!("grad{}", *grad_idx);
        *grad_idx += 1;
        let _ = writeln!(
            defs,
            "    <linearGradient id=\"{gid}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">\n\
             \x20     <stop offset=\"0%\" stop-color=\"{}\"/>\n\
             \x20     <stop offset=\"100%\" stop-color=\"{}\"/>\n\
             \x20   </linearGradient>",
            fc.to_svg_color(),
            gc.to_svg_color()
        );
        format!("url(#{gid})")
    } else if let Some(fc) = fill_c {
        fc.to_svg_color()
    } else {
        "none".to_string()
    };

    let stroke_attr = stroke_c
        .map(|c| c.to_svg_color())
        .unwrap_or_else(|| "none".to_string());
    let dash = dash_attr(st.dash_style(), sw.max(1.0));
    let rot = st.rotation_deg();
    let c = r.center();

    let mut attrs = String::new();
    if rot.abs() > 0.01 {
        let _ = write!(
            attrs,
            " transform=\"rotate({} {} {})\"",
            fmt_num(rot),
            fmt_num(c.x),
            fmt_num(c.y)
        );
    }
    if opacity < 0.999 {
        let _ = write!(attrs, " opacity=\"{:.3}\"", opacity);
    }
    if st.shadow() && kind != ShapeKind::Text {
        attrs.push_str(" filter=\"url(#ds)\"");
    }

    let _ = writeln!(body, "  <g{attrs}>");

    let common = format!(
        "fill=\"{fill_attr}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"{dash}",
        fmt_num(sw)
    );

    match kind {
        ShapeKind::Text => {}
        ShapeKind::Rectangle => {
            let rx = if st.is_rounded() {
                r.w.min(r.h) * st.arc_size_ratio()
            } else {
                0.0
            };
            let _ = writeln!(
                body,
                "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" ry=\"{}\" {common}/>",
                fmt_num(r.x), fmt_num(r.y), fmt_num(r.w), fmt_num(r.h), fmt_num(rx), fmt_num(rx)
            );
        }
        ShapeKind::Terminator | ShapeKind::Delay => {
            let rx = if kind == ShapeKind::Terminator {
                r.h * 0.5
            } else {
                r.h * 0.4
            };
            let _ = writeln!(
                body,
                "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" ry=\"{}\" {common}/>",
                fmt_num(r.x), fmt_num(r.y), fmt_num(r.w), fmt_num(r.h), fmt_num(rx), fmt_num(rx)
            );
        }
        ShapeKind::Ellipse => {
            let _ = writeln!(
                body,
                "    <ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" {common}/>",
                fmt_num(c.x), fmt_num(c.y), fmt_num(r.w * 0.5), fmt_num(r.h * 0.5)
            );
        }
        ShapeKind::OrGate | ShapeKind::SumGate => {
            let _ = writeln!(
                body,
                "    <ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" {common}/>",
                fmt_num(c.x), fmt_num(c.y), fmt_num(r.w * 0.5), fmt_num(r.h * 0.5)
            );
            if kind == ShapeKind::OrGate {
                let _ = writeln!(
                    body,
                    "    <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                    fmt_num(r.left()), fmt_num(c.y), fmt_num(r.right()), fmt_num(c.y), fmt_num(sw)
                );
                let _ = writeln!(
                    body,
                    "    <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                    fmt_num(c.x), fmt_num(r.top()), fmt_num(c.x), fmt_num(r.bottom()), fmt_num(sw)
                );
            } else {
                let rx = r.w * 0.35;
                let ry = r.h * 0.35;
                let _ = writeln!(
                    body,
                    "    <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                    fmt_num(c.x - rx), fmt_num(c.y - ry), fmt_num(c.x + rx), fmt_num(c.y + ry), fmt_num(sw)
                );
                let _ = writeln!(
                    body,
                    "    <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                    fmt_num(c.x + rx), fmt_num(c.y - ry), fmt_num(c.x - rx), fmt_num(c.y + ry), fmt_num(sw)
                );
            }
        }
        ShapeKind::Line => {
            let _ = writeln!(
                body,
                "    <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"{dash}/>",
                fmt_num(r.left()), fmt_num(c.y), fmt_num(r.right()), fmt_num(c.y), fmt_num(sw.max(1.0))
            );
        }
        ShapeKind::Cylinder => {
            let ry = (r.h * 0.14).min(18.0);
            let _ = writeln!(
                body,
                "    <path d=\"M {} {} A {} {} 0 0 1 {} {} L {} {} A {} {} 0 0 1 {} {} Z\" {common}/>",
                fmt_num(r.x), fmt_num(r.y + ry),
                fmt_num(r.w * 0.5), fmt_num(ry),
                fmt_num(r.right()), fmt_num(r.y + ry),
                fmt_num(r.right()), fmt_num(r.bottom() - ry),
                fmt_num(r.w * 0.5), fmt_num(ry),
                fmt_num(r.x), fmt_num(r.bottom() - ry),
            );
            let _ = writeln!(
                body,
                "    <path d=\"M {} {} A {} {} 0 0 0 {} {}\" fill=\"none\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                fmt_num(r.x), fmt_num(r.y + ry),
                fmt_num(r.w * 0.5), fmt_num(ry),
                fmt_num(r.right()), fmt_num(r.y + ry),
                fmt_num(sw)
            );
        }
        ShapeKind::Swimlane => {
            let hh = st.swimlane_header_size().min(r.h * 0.6);
            let _ = writeln!(
                body,
                "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"{dash}/>",
                fmt_num(r.x), fmt_num(r.y), fmt_num(r.w), fmt_num(r.h),
                scheme.default_paper_bg().to_svg_color(),
                fmt_num(sw)
            );
            let _ = writeln!(
                body,
                "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {common}/>",
                fmt_num(r.x), fmt_num(r.y), fmt_num(r.w), fmt_num(hh)
            );
        }
        ShapeKind::Process => {
            let inset = (r.w * 0.1).clamp(8.0, 20.0);
            let _ = writeln!(
                body,
                "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {common}/>",
                fmt_num(r.x), fmt_num(r.y), fmt_num(r.w), fmt_num(r.h)
            );
            let _ = writeln!(
                body,
                "    <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                fmt_num(r.x + inset), fmt_num(r.y), fmt_num(r.x + inset), fmt_num(r.bottom()), fmt_num(sw)
            );
            let _ = writeln!(
                body,
                "    <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                fmt_num(r.right() - inset), fmt_num(r.y), fmt_num(r.right() - inset), fmt_num(r.bottom()), fmt_num(sw)
            );
        }
        ShapeKind::InternalStorage => {
            let dx = (r.w * 0.2).clamp(10.0, 24.0);
            let dy = (r.h * 0.2).clamp(10.0, 24.0);
            let _ = writeln!(
                body,
                "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {common}/>",
                fmt_num(r.x), fmt_num(r.y), fmt_num(r.w), fmt_num(r.h)
            );
            let _ = writeln!(
                body,
                "    <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                fmt_num(r.x + dx), fmt_num(r.y), fmt_num(r.x + dx), fmt_num(r.bottom()), fmt_num(sw)
            );
            let _ = writeln!(
                body,
                "    <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                fmt_num(r.x), fmt_num(r.y + dy), fmt_num(r.right()), fmt_num(r.y + dy), fmt_num(sw)
            );
        }
        ShapeKind::Actor => {
            let hr = (r.w * 0.24).min(r.h * 0.16);
            let head_cy = r.y + hr + 2.0;
            let shoulder_y = head_cy + hr + r.h * 0.14;
            let hip_y = r.y + r.h * 0.68;
            let _ = writeln!(
                body,
                "    <circle cx=\"{}\" cy=\"{}\" r=\"{}\" {common}/>",
                fmt_num(c.x), fmt_num(head_cy), fmt_num(hr)
            );
            let _ = writeln!(
                body,
                "    <path d=\"M {} {} L {} {} M {} {} L {} {} M {} {} L {} {} M {} {} L {} {}\" fill=\"none\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                fmt_num(c.x), fmt_num(head_cy + hr), fmt_num(c.x), fmt_num(hip_y),
                fmt_num(r.x + r.w * 0.1), fmt_num(shoulder_y), fmt_num(r.right() - r.w * 0.1), fmt_num(shoulder_y),
                fmt_num(c.x), fmt_num(hip_y), fmt_num(r.x + r.w * 0.12), fmt_num(r.bottom()),
                fmt_num(c.x), fmt_num(hip_y), fmt_num(r.right() - r.w * 0.12), fmt_num(r.bottom()),
                fmt_num(sw.max(1.2))
            );
        }
        ShapeKind::Document | ShapeKind::MultiDocument => {
            let wave = r.h * 0.14;
            let d = format!(
                "M {} {} L {} {} L {} {} Q {} {} {} {} Q {} {} {} {} Z",
                fmt_num(r.x), fmt_num(r.y),
                fmt_num(r.right()), fmt_num(r.y),
                fmt_num(r.right()), fmt_num(r.bottom() - wave),
                fmt_num(r.x + r.w * 0.75), fmt_num(r.bottom() - wave * 2.0),
                fmt_num(c.x), fmt_num(r.bottom() - wave),
                fmt_num(r.x + r.w * 0.25), fmt_num(r.bottom() + wave * 0.4),
                fmt_num(r.x), fmt_num(r.bottom() - wave * 0.6),
            );
            if kind == ShapeKind::MultiDocument {
                let _ = writeln!(body, "    <path d=\"{d}\" transform=\"translate(6 -6)\" {common}/>");
            }
            let _ = writeln!(body, "    <path d=\"{d}\" {common}/>");
        }
        ShapeKind::Cloud => {
            let w = r.w;
            let h = r.h;
            let x = r.x;
            let y = r.y;
            let d = format!(
                "M {} {} C {} {} {} {} {} {} C {} {} {} {} {} {} C {} {} {} {} {} {} C {} {} {} {} {} {} C {} {} {} {} {} {} C {} {} {} {} {} {} Z",
                fmt_num(x + w * 0.25), fmt_num(y + h * 0.25),
                fmt_num(x + w * 0.05), fmt_num(y + h * 0.25),
                fmt_num(x), fmt_num(y + h * 0.50),
                fmt_num(x + w * 0.16), fmt_num(y + h * 0.55),
                fmt_num(x), fmt_num(y + h * 0.66),
                fmt_num(x + w * 0.18), fmt_num(y + h * 0.90),
                fmt_num(x + w * 0.34), fmt_num(y + h * 0.80),
                fmt_num(x + w * 0.45), fmt_num(y + h),
                fmt_num(x + w * 0.70), fmt_num(y + h),
                fmt_num(x + w * 0.80), fmt_num(y + h * 0.80),
                fmt_num(x + w), fmt_num(y + h * 0.80),
                fmt_num(x + w), fmt_num(y + h * 0.60),
                fmt_num(x + w * 0.875), fmt_num(y + h * 0.50),
                fmt_num(x + w), fmt_num(y + h * 0.30),
                fmt_num(x + w * 0.80), fmt_num(y + h * 0.10),
                fmt_num(x + w * 0.625), fmt_num(y + h * 0.20),
                fmt_num(x + w * 0.50), fmt_num(y + h * 0.05),
                fmt_num(x + w * 0.30), fmt_num(y + h * 0.05),
                fmt_num(x + w * 0.25), fmt_num(y + h * 0.25),
            );
            let _ = writeln!(body, "    <path d=\"{d}\" {common}/>");
        }
        ShapeKind::Note => {
            let fold = (r.w.min(r.h) * 0.22).clamp(12.0, 26.0);
            let pts = format!(
                "{},{} {},{} {},{} {},{} {},{}",
                fmt_num(r.x), fmt_num(r.y),
                fmt_num(r.right() - fold), fmt_num(r.y),
                fmt_num(r.right()), fmt_num(r.y + fold),
                fmt_num(r.right()), fmt_num(r.bottom()),
                fmt_num(r.x), fmt_num(r.bottom()),
            );
            let _ = writeln!(body, "    <polygon points=\"{pts}\" {common}/>");
            let _ = writeln!(
                body,
                "    <polyline points=\"{},{} {},{} {},{}\" fill=\"none\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                fmt_num(r.right() - fold), fmt_num(r.y),
                fmt_num(r.right() - fold), fmt_num(r.y + fold),
                fmt_num(r.right()), fmt_num(r.y + fold),
                fmt_num(sw)
            );
        }
        ShapeKind::Cube => {
            let d = (r.w.min(r.h) * 0.22).clamp(12.0, 26.0);
            let pts = format!(
                "{},{} {},{} {},{} {},{} {},{} {},{}",
                fmt_num(r.x), fmt_num(r.y + d),
                fmt_num(r.x + d), fmt_num(r.y),
                fmt_num(r.right()), fmt_num(r.y),
                fmt_num(r.right()), fmt_num(r.bottom() - d),
                fmt_num(r.right() - d), fmt_num(r.bottom()),
                fmt_num(r.x), fmt_num(r.bottom()),
            );
            let _ = writeln!(body, "    <polygon points=\"{pts}\" {common}/>");
            let _ = writeln!(
                body,
                "    <path d=\"M {} {} L {} {} L {} {} M {} {} L {} {}\" fill=\"none\" stroke=\"{stroke_attr}\" stroke-width=\"{}\"/>",
                fmt_num(r.x), fmt_num(r.y + d),
                fmt_num(r.right() - d), fmt_num(r.y + d),
                fmt_num(r.right()), fmt_num(r.y),
                fmt_num(r.right() - d), fmt_num(r.y + d),
                fmt_num(r.right() - d), fmt_num(r.bottom()),
                fmt_num(sw)
            );
        }
        other => {
            let poly = shape_polygon_points(other, r);
            let pts_str: String = poly
                .iter()
                .map(|p| format!("{},{}", fmt_num(p.x), fmt_num(p.y)))
                .collect::<Vec<_>>()
                .join(" ");
            let _ = writeln!(body, "    <polygon points=\"{pts_str}\" {common}/>");
        }
    }

    // Label text
    let label = cell.plain_label();
    if !label.trim().is_empty() {
        let font_size = st.font_size(12.0);
        let font_color = scheme.resolve_font(st.get("fontColor"));
        let align = st.h_align();
        let valign = st.v_align();
        let pad = st.spacing() + 2.0;

        let text_rect = match kind {
            ShapeKind::Swimlane => {
                let hh = st.swimlane_header_size().min(r.h * 0.6);
                Rect::new(r.x, r.y, r.w, hh)
            }
            ShapeKind::Actor => Rect::new(r.x - 30.0, r.bottom() + 4.0, r.w + 60.0, 32.0),
            ShapeKind::Callout => Rect::new(r.x, r.y, r.w, r.h * 0.72),
            _ => r,
        };

        let tx = match align {
            HAlign::Left => text_rect.x + pad,
            HAlign::Center => text_rect.x + text_rect.w * 0.5,
            HAlign::Right => text_rect.right() - pad,
        };
        let anchor = match align {
            HAlign::Left => "start",
            HAlign::Center => "middle",
            HAlign::Right => "end",
        };

        let lines: Vec<&str> = label.lines().collect();
        let line_h = font_size * 1.28;
        let block_h = lines.len() as f32 * line_h;
        let start_y = match valign {
            VAlign::Top => text_rect.y + pad + font_size * 0.85,
            VAlign::Middle => text_rect.y + (text_rect.h - block_h) * 0.5 + font_size * 0.85,
            VAlign::Bottom => text_rect.bottom() - pad - block_h + font_size * 0.85,
        };

        let weight = if st.is_bold() { "bold" } else { "normal" };
        let fstyle = if st.is_italic() { "italic" } else { "normal" };
        let mut deco = Vec::new();
        if st.is_underline() {
            deco.push("underline");
        }
        if st.is_strikethrough() {
            deco.push("line-through");
        }
        let deco_attr = if deco.is_empty() {
            String::new()
        } else {
            format!(" text-decoration=\"{}\"", deco.join(" "))
        };
        let family = xml_escape_attr(st.font_family());

        let _ = writeln!(
            body,
            "    <text x=\"{}\" y=\"{}\" font-family=\"{family}, Noto Sans, sans-serif\" font-size=\"{}\" font-weight=\"{weight}\" font-style=\"{fstyle}\"{deco_attr} fill=\"{}\" text-anchor=\"{anchor}\">",
            fmt_num(tx),
            fmt_num(start_y),
            fmt_num(font_size),
            font_color.to_svg_color()
        );
        for (i, line) in lines.iter().enumerate() {
            let dy = if i == 0 { 0.0 } else { line_h };
            let _ = writeln!(
                body,
                "      <tspan x=\"{}\" dy=\"{}\">{}</tspan>",
                fmt_num(tx),
                fmt_num(dy),
                xml_escape_text(line)
            );
        }
        let _ = writeln!(body, "    </text>");
    }

    let _ = writeln!(body, "  </g>");
}

fn emit_edge_svg(
    model: &GraphModel,
    cell: &Cell,
    scheme: ColorScheme,
    defs: &mut String,
    body: &mut String,
    marker_idx: &mut usize,
) {
    let pts = route_edge(model, cell);
    if pts.len() < 2 {
        return;
    }
    let st = &cell.style;
    let sw = st.stroke_width().max(1.0);
    let stroke_c = st
        .resolve_stroke_opt(scheme)
        .unwrap_or_else(|| scheme.default_stroke());
    let stroke_hex = stroke_c.to_svg_color();
    let dash = dash_attr(st.dash_style(), sw);

    let start_m = emit_marker(
        defs,
        marker_idx,
        st.start_arrow(),
        st.start_fill(),
        st.start_size(),
        &stroke_hex,
        true,
    );
    let end_m = emit_marker(
        defs,
        marker_idx,
        st.end_arrow(),
        st.end_fill(),
        st.end_size(),
        &stroke_hex,
        false,
    );

    let mut d = String::new();
    let _ = write!(d, "M {} {}", fmt_num(pts[0].x), fmt_num(pts[0].y));
    for p in &pts[1..] {
        let _ = write!(d, " L {} {}", fmt_num(p.x), fmt_num(p.y));
    }

    let mut extra = String::new();
    if let Some(id) = start_m {
        let _ = write!(extra, " marker-start=\"url(#{id})\"");
    }
    if let Some(id) = end_m {
        let _ = write!(extra, " marker-end=\"url(#{id})\"");
    }
    if st.opacity() < 0.999 {
        let _ = write!(extra, " opacity=\"{:.3}\"", st.opacity());
    }

    let _ = writeln!(
        body,
        "  <path d=\"{d}\" fill=\"none\" stroke=\"{stroke_hex}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{dash}{extra}/>",
        fmt_num(sw)
    );

    let label = cell.plain_label();
    if !label.trim().is_empty() {
        let mid = polyline_midpoint(&pts);
        let fs = st.font_size(11.0);
        let fc = scheme.resolve_font(st.get("fontColor"));
        let bg = scheme
            .resolve_optional(st.get("labelBackgroundColor"))
            .unwrap_or_else(|| scheme.default_paper_bg());
        let w = (label.len() as f32 * fs * 0.58 + 8.0).max(22.0);
        let h = fs + 6.0;
        let _ = writeln!(
            body,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"2\" fill=\"{}\" opacity=\"0.92\"/>",
            fmt_num(mid.x - w * 0.5),
            fmt_num(mid.y - h * 0.5),
            fmt_num(w),
            fmt_num(h),
            bg.to_svg_color()
        );
        let _ = writeln!(
            body,
            "  <text x=\"{}\" y=\"{}\" font-family=\"Helvetica, Noto Sans, sans-serif\" font-size=\"{}\" fill=\"{}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(mid.x),
            fmt_num(mid.y),
            fmt_num(fs),
            fc.to_svg_color(),
            xml_escape_text(&label)
        );
    }
}

fn emit_marker(
    defs: &mut String,
    counter: &mut usize,
    arrow: ArrowHead,
    filled: bool,
    size: f32,
    color: &str,
    is_start: bool,
) -> Option<String> {
    if arrow == ArrowHead::None {
        return None;
    }
    let id = format!("m{}", *counter);
    *counter += 1;
    let orient = if is_start { "auto-start-reverse" } else { "auto" };
    let fill = if filled { color } else { "#ffffff" };
    let s = size.max(4.0);
    let shape = match arrow {
        ArrowHead::Classic | ArrowHead::Block => format!(
            "<path d=\"M 0 0 L {s} {} L 0 {s} z\" fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"1\"/>",
            fmt_num(s * 0.5)
        ),
        ArrowHead::Open => format!(
            "<path d=\"M 0 0 L {s} {} L 0 {s}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"1.4\"/>",
            fmt_num(s * 0.5)
        ),
        ArrowHead::Oval => {
            let r = s * 0.4;
            format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"1\"/>",
                fmt_num(s * 0.5),
                fmt_num(s * 0.5),
                fmt_num(r)
            )
        }
        ArrowHead::Diamond | ArrowHead::DiamondThin => {
            let h = s * 0.5;
            format!(
                "<path d=\"M 0 {h} L {h} 0 L {s} {h} L {h} {s} z\" fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"1\"/>"
            )
        }
        ArrowHead::None => unreachable!(),
    };
    let _ = writeln!(
        defs,
        "    <marker id=\"{id}\" viewBox=\"0 0 {s} {s}\" refX=\"{}\" refY=\"{}\" markerWidth=\"{}\" markerHeight=\"{}\" orient=\"{orient}\">{shape}</marker>",
        fmt_num(s * 0.9),
        fmt_num(s * 0.5),
        fmt_num(s * 0.95),
        fmt_num(s * 0.95),
    );
    Some(id)
}

/// Shared polygon geometry for non-curved draw.io shapes (also usable by the egui renderer).
pub fn shape_polygon_points(kind: ShapeKind, r: Rect) -> Vec<Point> {
    let c = r.center();
    match kind {
        ShapeKind::Rhombus => vec![
            Point::new(c.x, r.top()),
            Point::new(r.right(), c.y),
            Point::new(c.x, r.bottom()),
            Point::new(r.left(), c.y),
        ],
        ShapeKind::Triangle => vec![
            Point::new(r.left(), r.top()),
            Point::new(r.right(), c.y),
            Point::new(r.left(), r.bottom()),
        ],
        ShapeKind::Parallelogram => {
            let off = (r.w * 0.18).min(24.0);
            vec![
                Point::new(r.left() + off, r.top()),
                Point::new(r.right(), r.top()),
                Point::new(r.right() - off, r.bottom()),
                Point::new(r.left(), r.bottom()),
            ]
        }
        ShapeKind::Hexagon => {
            let off = (r.w * 0.2).min(28.0);
            vec![
                Point::new(r.left() + off, r.top()),
                Point::new(r.right() - off, r.top()),
                Point::new(r.right(), c.y),
                Point::new(r.right() - off, r.bottom()),
                Point::new(r.left() + off, r.bottom()),
                Point::new(r.left(), c.y),
            ]
        }
        ShapeKind::Trapezoid => {
            let off = (r.w * 0.18).min(26.0);
            vec![
                Point::new(r.left() + off, r.top()),
                Point::new(r.right() - off, r.top()),
                Point::new(r.right(), r.bottom()),
                Point::new(r.left(), r.bottom()),
            ]
        }
        ShapeKind::Step => {
            let off = (r.w * 0.18).min(24.0);
            vec![
                Point::new(r.left(), r.top()),
                Point::new(r.right() - off, r.top()),
                Point::new(r.right(), c.y),
                Point::new(r.right() - off, r.bottom()),
                Point::new(r.left(), r.bottom()),
                Point::new(r.left() + off, c.y),
            ]
        }
        ShapeKind::Card => {
            let cut = (r.w.min(r.h) * 0.26).clamp(12.0, 26.0);
            vec![
                Point::new(r.left() + cut, r.top()),
                Point::new(r.right(), r.top()),
                Point::new(r.right(), r.bottom()),
                Point::new(r.left(), r.bottom()),
                Point::new(r.left(), r.top() + cut),
            ]
        }
        ShapeKind::Callout => {
            let bh = r.h * 0.72;
            vec![
                Point::new(r.left(), r.top()),
                Point::new(r.right(), r.top()),
                Point::new(r.right(), r.top() + bh),
                Point::new(r.left() + r.w * 0.45, r.top() + bh),
                Point::new(r.left() + r.w * 0.28, r.bottom()),
                Point::new(r.left() + r.w * 0.28, r.top() + bh),
                Point::new(r.left(), r.top() + bh),
            ]
        }
        ShapeKind::OffPage => {
            let mid_y = r.top() + r.h * 0.68;
            vec![
                Point::new(r.left(), r.top()),
                Point::new(r.right(), r.top()),
                Point::new(r.right(), mid_y),
                Point::new(c.x, r.bottom()),
                Point::new(r.left(), mid_y),
            ]
        }
        ShapeKind::ManualInput => {
            let slant = r.h * 0.28;
            vec![
                Point::new(r.left(), r.top() + slant),
                Point::new(r.right(), r.top()),
                Point::new(r.right(), r.bottom()),
                Point::new(r.left(), r.bottom()),
            ]
        }
        ShapeKind::Display => {
            let off = r.w * 0.16;
            vec![
                Point::new(r.left(), c.y),
                Point::new(r.left() + off, r.top()),
                Point::new(r.right() - off * 0.5, r.top()),
                Point::new(r.right(), c.y),
                Point::new(r.right() - off * 0.5, r.bottom()),
                Point::new(r.left() + off, r.bottom()),
            ]
        }
        ShapeKind::Tape => {
            let off = r.w * 0.1;
            vec![
                Point::new(r.left(), r.top()),
                Point::new(r.right(), r.top()),
                Point::new(r.right() - off, c.y),
                Point::new(r.right(), r.bottom()),
                Point::new(r.left(), r.bottom()),
                Point::new(r.left() + off, c.y),
            ]
        }
        ShapeKind::BlockArrow => {
            let head_x = r.right() - (r.w * 0.28).min(r.h * 0.85);
            let shaft_top = r.top() + r.h * 0.24;
            let shaft_bot = r.bottom() - r.h * 0.24;
            vec![
                Point::new(r.left(), shaft_top),
                Point::new(head_x, shaft_top),
                Point::new(head_x, r.top()),
                Point::new(r.right(), c.y),
                Point::new(head_x, r.bottom()),
                Point::new(head_x, shaft_bot),
                Point::new(r.left(), shaft_bot),
            ]
        }
        ShapeKind::Star => {
            let mut pts = Vec::with_capacity(10);
            let rx_o = r.w * 0.5;
            let ry_o = r.h * 0.5;
            let rx_i = rx_o * 0.42;
            let ry_i = ry_o * 0.42;
            for i in 0..10 {
                let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let (rx, ry) = if i % 2 == 0 {
                    (rx_o, ry_o)
                } else {
                    (rx_i, ry_i)
                };
                pts.push(Point::new(c.x + angle.cos() * rx, c.y + angle.sin() * ry));
            }
            pts
        }
        _ => vec![
            Point::new(r.left(), r.top()),
            Point::new(r.right(), r.top()),
            Point::new(r.right(), r.bottom()),
            Point::new(r.left(), r.bottom()),
        ],
    }
}

impl crate::model::CellStyle {
    pub(crate) fn resolve_fill_opt(&self, scheme: ColorScheme) -> Option<Rgba> {
        let kind = self.shape_kind();
        if kind == ShapeKind::Text || kind == ShapeKind::Line {
            return None;
        }
        scheme.resolve_fill(self.get("fillColor"))
    }

    pub(crate) fn resolve_stroke_opt(&self, scheme: ColorScheme) -> Option<Rgba> {
        let kind = self.shape_kind();
        if kind == ShapeKind::Text {
            return None;
        }
        scheme.resolve_stroke(self.get("strokeColor"))
    }
}
