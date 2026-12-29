use std::io::{Read, Write};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};

use crate::model::{Cell, CellKind, CellStyle, Document, Geometry, GraphModel, Page, Point};

/// Matches JS `encodeURIComponent` safe set so compressed `.drawio` files stay compatible.
const ENCODE_URI_COMPONENT_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

#[derive(Debug, Clone)]
pub struct CodecError(pub String);

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CodecError {}

impl From<roxmltree::Error> for CodecError {
    fn from(e: roxmltree::Error) -> Self {
        Self(format!("XML parse error: {e}"))
    }
}

/// Decodes a `.drawio` / `.xml` file (`<mxfile>` with 1+ compressed or plain `<diagram>` pages,
/// or a standalone `<mxGraphModel>`).
pub fn decode_mxfile(xml: &str) -> Result<Document, CodecError> {
    let trimmed = xml.trim_start_matches('\u{feff}').trim();
    let doc = roxmltree::Document::parse(trimmed)?;
    let root = doc.root_element();

    match root.tag_name().name() {
        "mxfile" => {
            let host = root.attribute("host").unwrap_or("diagrams-rs").to_string();
            let version = root.attribute("version").unwrap_or("26.0.0").to_string();
            let mut pages = Vec::new();
            let mut any_compressed = false;

            for (i, node) in root
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == "diagram")
                .enumerate()
            {
                let id = node
                    .attribute("id")
                    .map(String::from)
                    .unwrap_or_else(|| format!("page-{}", i + 1));
                let name = node
                    .attribute("name")
                    .map(String::from)
                    .unwrap_or_else(|| format!("Page-{}", i + 1));

                let model = if let Some(model_el) = node
                    .children()
                    .find(|n| n.is_element() && n.tag_name().name() == "mxGraphModel")
                {
                    parse_model_node(model_el)?
                } else {
                    let payload = collect_text_content(node);
                    let payload = payload.trim();
                    if payload.is_empty() {
                        GraphModel::default()
                    } else {
                        any_compressed = true;
                        let decompressed = decompress_diagram_payload(payload)?;
                        decode_mxgraph_model(&decompressed)?
                    }
                };
                pages.push(Page { id, name, model });
            }

            if pages.is_empty() {
                pages.push(Page::new("page-1", "Page-1"));
            }

            Ok(Document {
                pages,
                host,
                version,
                compressed: any_compressed,
            })
        }
        "mxGraphModel" => {
            let model = parse_model_node(root)?;
            Ok(Document {
                pages: vec![Page {
                    id: "page-1".to_string(),
                    name: "Page-1".to_string(),
                    model,
                }],
                host: "diagrams-rs".to_string(),
                version: "26.0.0".to_string(),
                compressed: false,
            })
        }
        other => Err(CodecError(format!(
            "Unsupported XML root element <{other}> (expected <mxfile> or <mxGraphModel>)"
        ))),
    }
}

pub fn decode_mxgraph_model(xml: &str) -> Result<GraphModel, CodecError> {
    let trimmed = xml.trim_start_matches('\u{feff}').trim();
    let doc = roxmltree::Document::parse(trimmed)?;
    let root = doc.root_element();
    if root.tag_name().name() != "mxGraphModel" {
        return Err(CodecError(format!(
            "Expected <mxGraphModel>, found <{}>",
            root.tag_name().name()
        )));
    }
    parse_model_node(root)
}

fn collect_text_content(node: roxmltree::Node<'_, '_>) -> String {
    let mut s = String::new();
    for ch in node.children() {
        if ch.is_text()
            && let Some(t) = ch.text()
        {
            s.push_str(t);
        }
    }
    s
}

fn decompress_diagram_payload(payload: &str) -> Result<String, CodecError> {
    let cleaned: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = STANDARD
        .decode(cleaned.as_bytes())
        .map_err(|e| CodecError(format!("Base64 decode failed: {e}")))?;

    let mut decoder = DeflateDecoder::new(&bytes[..]);
    let mut inflated = Vec::new();
    decoder
        .read_to_end(&mut inflated)
        .map_err(|e| CodecError(format!("Deflate decompress failed: {e}")))?;

    let raw = String::from_utf8(inflated)
        .map_err(|e| CodecError(format!("Decompressed payload is not UTF-8: {e}")))?;

    if raw.trim_start().starts_with('<') {
        Ok(raw)
    } else {
        percent_decode_str(&raw)
            .decode_utf8()
            .map(|c| c.into_owned())
            .map_err(|e| CodecError(format!("URI decode failed: {e}")))
    }
}

fn compress_diagram_payload(model_xml: &str) -> Result<String, CodecError> {
    let encoded = utf8_percent_encode(model_xml, ENCODE_URI_COMPONENT_SET).to_string();
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(encoded.as_bytes())
        .map_err(|e| CodecError(format!("Deflate compress failed: {e}")))?;
    let bytes = encoder
        .finish()
        .map_err(|e| CodecError(format!("Deflate finish failed: {e}")))?;
    Ok(STANDARD.encode(bytes))
}

fn parse_model_node(el: roxmltree::Node<'_, '_>) -> Result<GraphModel, CodecError> {
    let mut model = GraphModel::default();
    model.cells.clear();

    model.grid = attr_bool(el, "grid", true);
    model.grid_size = attr_f32(el, "gridSize", 10.0).max(2.0);
    model.guides = attr_bool(el, "guides", true);
    model.tooltips = attr_bool(el, "tooltips", true);
    model.connect = attr_bool(el, "connect", true);
    model.arrows = attr_bool(el, "arrows", true);
    model.page_view = attr_bool(el, "page", true);
    model.page_scale = attr_f32(el, "pageScale", 1.0).max(0.1);
    model.page_width = attr_f32(el, "pageWidth", 827.0).max(100.0);
    model.page_height = attr_f32(el, "pageHeight", 1169.0).max(100.0);
    model.math = attr_bool(el, "math", false);
    model.shadow = attr_bool(el, "shadow", false);
    model.background = el
        .attribute("background")
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none"))
        .map(String::from);

    if let Some(root_el) = el
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "root")
    {
        for child in root_el.children().filter(|n| n.is_element()) {
            match child.tag_name().name() {
                "mxCell" => {
                    model.cells.push(parse_cell(child, None));
                }
                "object" | "UserObject" => {
                    if let Some(inner) = child
                        .children()
                        .find(|n| n.is_element() && n.tag_name().name() == "mxCell")
                    {
                        model.cells.push(parse_cell(inner, Some(child)));
                    }
                }
                _ => {}
            }
        }
    }

    model.ensure_layers();
    Ok(model)
}

fn parse_cell(el: roxmltree::Node<'_, '_>, wrapper: Option<roxmltree::Node<'_, '_>>) -> Cell {
    let id = wrapper
        .and_then(|w| w.attribute("id"))
        .or_else(|| el.attribute("id"))
        .unwrap_or("")
        .to_string();
    let parent = el.attribute("parent").map(String::from);
    let is_vertex = attr_bool(el, "vertex", false);
    let is_edge = attr_bool(el, "edge", false);

    let kind = if id == "0" || parent.is_none() {
        CellKind::Root
    } else if is_edge {
        CellKind::Edge
    } else if is_vertex {
        CellKind::Vertex
    } else if parent.as_deref() == Some("0") {
        CellKind::Layer
    } else {
        CellKind::Vertex
    };

    let value = wrapper
        .and_then(|w| w.attribute("label"))
        .or_else(|| el.attribute("value"))
        .unwrap_or("")
        .to_string();
    let link = wrapper.and_then(|w| w.attribute("link")).map(String::from);
    let tooltip = wrapper
        .and_then(|w| w.attribute("tooltip"))
        .map(String::from);

    let style = CellStyle::parse(el.attribute("style").unwrap_or(""));
    let locked = style.get("locked") == Some("1");

    let mut geometry = Geometry::default();
    if let Some(geo_el) = el
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "mxGeometry")
    {
        geometry.x = attr_f32(geo_el, "x", 0.0);
        geometry.y = attr_f32(geo_el, "y", 0.0);
        geometry.width = attr_f32(geo_el, "width", if is_edge { 0.0 } else { 120.0 });
        geometry.height = attr_f32(geo_el, "height", if is_edge { 0.0 } else { 60.0 });
        geometry.relative = attr_bool(geo_el, "relative", false);

        for sub in geo_el.children().filter(|n| n.is_element()) {
            match sub.tag_name().name() {
                "mxPoint" => {
                    let pt = Point::new(attr_f32(sub, "x", 0.0), attr_f32(sub, "y", 0.0));
                    match sub.attribute("as") {
                        Some("sourcePoint") => geometry.source_point = Some(pt),
                        Some("targetPoint") => geometry.target_point = Some(pt),
                        Some("offset") => geometry.offset = Some(pt),
                        _ => {}
                    }
                }
                "Array" if sub.attribute("as") == Some("points") => {
                    for p_el in sub
                        .children()
                        .filter(|n| n.is_element() && n.tag_name().name() == "mxPoint")
                    {
                        geometry
                            .points
                            .push(Point::new(attr_f32(p_el, "x", 0.0), attr_f32(p_el, "y", 0.0)));
                    }
                }
                _ => {}
            }
        }
    }

    let mut extra_attrs = std::collections::BTreeMap::new();
    if let Some(w) = wrapper {
        for a in w.attributes() {
            if !matches!(a.name(), "id" | "label" | "link" | "tooltip") {
                extra_attrs.insert(a.name().to_string(), a.value().to_string());
            }
        }
    }

    Cell {
        id,
        parent,
        kind,
        value,
        style,
        geometry,
        source: el.attribute("source").map(String::from),
        target: el.attribute("target").map(String::from),
        connectable: attr_bool(el, "connectable", true),
        visible: attr_bool(el, "visible", true),
        collapsed: attr_bool(el, "collapsed", false),
        locked,
        link,
        tooltip,
        extra_attrs,
    }
}

fn attr_bool(el: roxmltree::Node<'_, '_>, name: &str, default: bool) -> bool {
    match el.attribute(name) {
        Some("1") | Some("true") => true,
        Some("0") | Some("false") => false,
        _ => default,
    }
}

fn attr_f32(el: roxmltree::Node<'_, '_>, name: &str, default: f32) -> f32 {
    el.attribute(name)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

/// Encodes a `Document` as valid draw.io `<mxfile>` XML.
pub fn encode_mxfile(doc: &Document, compressed: bool) -> Result<String, CodecError> {
    let mut out = String::new();
    out.push_str(&format!(
        "<mxfile host=\"{}\" agent=\"diagrams-rs\" version=\"{}\" pages=\"{}\">\n",
        xml_escape_attr(&doc.host),
        xml_escape_attr(&doc.version),
        doc.pages.len()
    ));

    for page in &doc.pages {
        out.push_str(&format!(
            "  <diagram id=\"{}\" name=\"{}\">",
            xml_escape_attr(&page.id),
            xml_escape_attr(&page.name)
        ));
        let model_xml = encode_mxgraph_model(&page.model);
        if compressed {
            let payload = compress_diagram_payload(&model_xml)?;
            out.push_str(&payload);
        } else {
            out.push('\n');
            for line in model_xml.lines() {
                out.push_str("    ");
                out.push_str(line);
                out.push('\n');
            }
            out.push_str("  ");
        }
        out.push_str("</diagram>\n");
    }

    out.push_str("</mxfile>\n");
    Ok(out)
}

/// Encodes a single `<mxGraphModel>` as pretty XML.
pub fn encode_mxgraph_model(model: &GraphModel) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "<mxGraphModel dx=\"1000\" dy=\"800\" grid=\"{}\" gridSize=\"{}\" guides=\"{}\" tooltips=\"{}\" connect=\"{}\" arrows=\"{}\" fold=\"1\" page=\"{}\" pageScale=\"{}\" pageWidth=\"{}\" pageHeight=\"{}\" math=\"{}\" shadow=\"{}\"",
        b01(model.grid),
        fmt_num(model.grid_size),
        b01(model.guides),
        b01(model.tooltips),
        b01(model.connect),
        b01(model.arrows),
        b01(model.page_view),
        fmt_num(model.page_scale),
        fmt_num(model.page_width),
        fmt_num(model.page_height),
        b01(model.math),
        b01(model.shadow),
    ));
    if let Some(bg) = &model.background
        && !bg.is_empty()
    {
        out.push_str(&format!(" background=\"{}\"", xml_escape_attr(bg)));
    }
    out.push_str(">\n  <root>\n");

    for cell in &model.cells {
        let style_str = cell.style.serialize();
        let has_wrapper = cell.link.is_some() || cell.tooltip.is_some() || !cell.extra_attrs.is_empty();
        let indent = if has_wrapper { "      " } else { "    " };

        if has_wrapper {
            out.push_str(&format!(
                "    <UserObject id=\"{}\" label=\"{}\"",
                xml_escape_attr(&cell.id),
                xml_escape_attr(&cell.value)
            ));
            if let Some(link) = &cell.link {
                out.push_str(&format!(" link=\"{}\"", xml_escape_attr(link)));
            }
            if let Some(tip) = &cell.tooltip {
                out.push_str(&format!(" tooltip=\"{}\"", xml_escape_attr(tip)));
            }
            for (k, v) in &cell.extra_attrs {
                out.push_str(&format!(" {k}=\"{}\"", xml_escape_attr(v)));
            }
            out.push_str(">\n");
        }

        out.push_str(&format!("{indent}<mxCell"));
        if !has_wrapper {
            out.push_str(&format!(" id=\"{}\"", xml_escape_attr(&cell.id)));
        }
        if !has_wrapper && matches!(cell.kind, CellKind::Vertex | CellKind::Edge) {
            out.push_str(&format!(" value=\"{}\"", xml_escape_attr(&cell.value)));
        } else if !has_wrapper && !cell.value.is_empty() {
            out.push_str(&format!(" value=\"{}\"", xml_escape_attr(&cell.value)));
        }
        if !style_str.is_empty() {
            out.push_str(&format!(" style=\"{}\"", xml_escape_attr(&style_str)));
        }
        if let Some(parent) = &cell.parent {
            out.push_str(&format!(" parent=\"{}\"", xml_escape_attr(parent)));
        }
        match cell.kind {
            CellKind::Vertex => out.push_str(" vertex=\"1\""),
            CellKind::Edge => {
                out.push_str(" edge=\"1\"");
                if let Some(s) = &cell.source {
                    out.push_str(&format!(" source=\"{}\"", xml_escape_attr(s)));
                }
                if let Some(t) = &cell.target {
                    out.push_str(&format!(" target=\"{}\"", xml_escape_attr(t)));
                }
            }
            CellKind::Root | CellKind::Layer => {}
        }
        if !cell.connectable {
            out.push_str(" connectable=\"0\"");
        }
        if !cell.visible {
            out.push_str(" visible=\"0\"");
        }
        if cell.collapsed {
            out.push_str(" collapsed=\"1\"");
        }

        if matches!(cell.kind, CellKind::Root | CellKind::Layer) {
            out.push_str(" />\n");
        } else {
            out.push_str(">\n");
            let g = &cell.geometry;
            let has_geo_children =
                g.source_point.is_some() || g.target_point.is_some() || g.offset.is_some() || !g.points.is_empty();
            if cell.kind == CellKind::Vertex {
                out.push_str(&format!(
                    "{indent}  <mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"",
                    fmt_num(g.x),
                    fmt_num(g.y),
                    fmt_num(g.width),
                    fmt_num(g.height)
                ));
            } else {
                out.push_str(&format!("{indent}  <mxGeometry relative=\"1\" as=\"geometry\""));
            }
            if has_geo_children {
                out.push_str(">\n");
                if let Some(p) = g.source_point {
                    out.push_str(&format!(
                        "{indent}    <mxPoint x=\"{}\" y=\"{}\" as=\"sourcePoint\" />\n",
                        fmt_num(p.x),
                        fmt_num(p.y)
                    ));
                }
                if let Some(p) = g.target_point {
                    out.push_str(&format!(
                        "{indent}    <mxPoint x=\"{}\" y=\"{}\" as=\"targetPoint\" />\n",
                        fmt_num(p.x),
                        fmt_num(p.y)
                    ));
                }
                if let Some(p) = g.offset {
                    out.push_str(&format!(
                        "{indent}    <mxPoint x=\"{}\" y=\"{}\" as=\"offset\" />\n",
                        fmt_num(p.x),
                        fmt_num(p.y)
                    ));
                }
                if !g.points.is_empty() {
                    out.push_str(&format!("{indent}    <Array as=\"points\">\n"));
                    for p in &g.points {
                        out.push_str(&format!(
                            "{indent}      <mxPoint x=\"{}\" y=\"{}\" />\n",
                            fmt_num(p.x),
                            fmt_num(p.y)
                        ));
                    }
                    out.push_str(&format!("{indent}    </Array>\n"));
                }
                out.push_str(&format!("{indent}  </mxGeometry>\n"));
            } else {
                out.push_str(" />\n");
            }
            out.push_str(&format!("{indent}</mxCell>\n"));
        }

        if has_wrapper {
            out.push_str("    </UserObject>\n");
        }
    }

    out.push_str("  </root>\n</mxGraphModel>");
    out
}

fn b01(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

pub fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.005 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub fn xml_escape_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#xa;"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

pub fn xml_escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}
