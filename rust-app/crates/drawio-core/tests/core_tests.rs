use drawio_core::{
    codec::{decode_mxfile, encode_mxfile},
    color::ColorScheme,
    export::{export_png, export_svg},
    history::History,
    routing::{hit_test_cell, route_edge},
    templates::build_template,
    CellKind, Point,
};

#[test]
fn roundtrip_plain_and_compressed_mxfile() {
    let doc = build_template("Flowchart");
    assert_eq!(doc.pages.len(), 2);

    let plain_xml = encode_mxfile(&doc, false).expect("encode plain");
    let decoded_plain = decode_mxfile(&plain_xml).expect("decode plain");
    assert_eq!(decoded_plain.pages.len(), 2);
    assert_eq!(
        decoded_plain.pages[0].model.cells.len(),
        doc.pages[0].model.cells.len()
    );

    let comp_xml = encode_mxfile(&doc, true).expect("encode compressed");
    let decoded_comp = decode_mxfile(&comp_xml).expect("decode compressed");
    assert_eq!(decoded_comp.pages.len(), 2);
    assert!(decoded_comp.compressed);
    assert_eq!(
        decoded_comp.pages[0].model.cells.len(),
        doc.pages[0].model.cells.len()
    );
    assert_eq!(decoded_comp.pages[0].name, doc.pages[0].name);
}

#[test]
fn decode_real_drawio_repo_templates() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../src/main/webapp/templates/basic");
    let templates = [
        base.join("flowchart.xml"),
        base.join("classes.xml"),
        base.join("erd.xml"),
        base.join("orgchart.xml"),
    ];
    for path in templates {
        if let Ok(xml) = std::fs::read_to_string(&path) {
            let doc = decode_mxfile(&xml)
                .unwrap_or_else(|e| panic!("failed to decode {}: {e}", path.display()));
            assert!(!doc.pages.is_empty(), "{} has no pages", path.display());
            let drawables = doc.pages[0]
                .model
                .cells
                .iter()
                .filter(|c| c.is_drawable())
                .count();
            assert!(drawables > 0, "{} had zero drawable cells", path.display());
        }
    }
}

#[test]
fn routing_and_hit_testing() {
    let doc = build_template("Flowchart");
    let model = &doc.pages[0].model;
    let edge = model
        .cells
        .iter()
        .find(|c| c.kind == CellKind::Edge)
        .expect("has edge");
    let pts = route_edge(model, edge);
    assert!(pts.len() >= 2);

    // Hit test center of "Start" node (260, 50, 140, 50)
    let hit = hit_test_cell(model, Point::new(330.0, 75.0), 6.0);
    assert!(hit.is_some());
}

#[test]
fn undo_redo_history() {
    let mut h = History::new(10);
    let mut d = build_template("Blank Diagram");
    h.push(d.clone());
    d.pages[0]
        .model
        .add_vertex("Box", "rounded=1;", 10.0, 10.0, 100.0, 50.0);
    assert!(h.can_undo());
    let undone = h.undo(d.clone()).expect("undo");
    assert_eq!(
        undone.pages[0]
            .model
            .cells
            .iter()
            .filter(|c| c.is_drawable())
            .count(),
        0
    );
    let redone = h.redo(undone).expect("redo");
    assert_eq!(
        redone.pages[0]
            .model
            .cells
            .iter()
            .filter(|c| c.is_drawable())
            .count(),
        1
    );
}

#[test]
fn svg_and_png_export_succeeds() {
    let doc = build_template("System Architecture");
    let svg = export_svg(&doc.pages[0].model, ColorScheme::Light, 24.0);
    assert!(svg.starts_with("<?xml"));
    assert!(svg.contains("<svg"));
    assert!(svg.contains("API Gateway"));

    let png = export_png(&doc.pages[0].model, ColorScheme::Light, 1.0, 20.0)
        .expect("export png");
    assert!(png.len() > 500, "png unexpectedly small: {}", png.len());
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");

    let dark_svg = export_svg(&doc.pages[0].model, ColorScheme::Dark, 24.0);
    assert!(dark_svg.contains("#18181a"));
}

#[test]
fn style_serialization_preserves_unknown_keys() {
    let st = drawio_core::CellStyle::parse(
        "rounded=1;whiteSpace=wrap;jettySize=auto;customFlag=42;",
    );
    assert!(st.is_rounded());
    assert_eq!(st.get("jettySize"), Some("auto"));
    assert_eq!(st.get("customFlag"), Some("42"));
    let out = st.serialize();
    assert!(out.contains("jettySize=auto"));
    assert!(out.contains("customFlag=42"));
}
