use crate::model::{Document, Page};

#[derive(Debug, Clone)]
pub struct DiagramTemplate {
    pub name: &'static str,
    pub description: &'static str,
}

pub fn template_catalog() -> Vec<DiagramTemplate> {
    vec![
        DiagramTemplate {
            name: "Blank Diagram",
            description: "Start with an empty page",
        },
        DiagramTemplate {
            name: "Flowchart",
            description: "Decision workflow with Start, Process, Decision, and Database",
        },
        DiagramTemplate {
            name: "System Architecture",
            description: "Client, API Gateway, microservices, cache, and PostgreSQL",
        },
        DiagramTemplate {
            name: "UML Class Diagram",
            description: "Basic object-oriented classes and relations",
        },
    ]
}

pub fn build_template(name: &str) -> Document {
    match name {
        "Flowchart" => build_flowchart(),
        "System Architecture" => build_architecture(),
        "UML Class Diagram" => build_uml_classes(),
        _ => Document::new_blank(),
    }
}

fn build_flowchart() -> Document {
    let mut doc = Document::new_blank();
    let m = &mut doc.pages[0].model;
    m.page_width = 827.0;
    m.page_height = 1169.0;

    let start = m.add_vertex(
        "Start",
        "shape=mxgraph.flowchart.terminator;whiteSpace=wrap;html=1;fillColor=#d5e8d4;strokeColor=#82b366;fontStyle=1;",
        260.0, 50.0, 140.0, 50.0,
    );
    let input = m.add_vertex(
        "Receive Request",
        "shape=parallelogram;whiteSpace=wrap;html=1;fillColor=#dae8fc;strokeColor=#6c8ebf;",
        255.0, 140.0, 150.0, 60.0,
    );
    let valid = m.add_vertex(
        "Valid?",
        "rhombus;whiteSpace=wrap;html=1;fillColor=#fff2cc;strokeColor=#d6b656;",
        270.0, 240.0, 120.0, 80.0,
    );
    let error = m.add_vertex(
        "Return 400 Error",
        "rounded=1;whiteSpace=wrap;html=1;fillColor=#f8cecc;strokeColor=#b85450;",
        470.0, 250.0, 140.0, 60.0,
    );
    let process = m.add_vertex(
        "Process Data",
        "rounded=1;whiteSpace=wrap;html=1;fillColor=#dae8fc;strokeColor=#6c8ebf;shadow=1;",
        260.0, 370.0, 140.0, 60.0,
    );
    let db = m.add_vertex(
        "Database",
        "shape=cylinder3;whiteSpace=wrap;html=1;fillColor=#e1d5e7;strokeColor=#9673a6;",
        80.0, 355.0, 90.0, 90.0,
    );
    let done = m.add_vertex(
        "Done",
        "shape=mxgraph.flowchart.terminator;whiteSpace=wrap;html=1;fillColor=#d5e8d4;strokeColor=#82b366;fontStyle=1;",
        260.0, 480.0, 140.0, 50.0,
    );
    let note = m.add_vertex(
        "Tip: Double-click any\nshape or arrow to edit",
        "shape=note;whiteSpace=wrap;html=1;fillColor=#fff2cc;strokeColor=#d6b656;fontSize=11;",
        470.0, 360.0, 160.0, 80.0,
    );
    let _ = note;

    m.add_edge("", "edgeStyle=orthogonalEdgeStyle;rounded=1;endArrow=classic;html=1;", Some(start), Some(input.clone()), None, None);
    m.add_edge("", "edgeStyle=orthogonalEdgeStyle;rounded=1;endArrow=classic;html=1;", Some(input), Some(valid.clone()), None, None);
    m.add_edge("No", "edgeStyle=orthogonalEdgeStyle;rounded=1;endArrow=classic;html=1;", Some(valid.clone()), Some(error), None, None);
    m.add_edge("Yes", "edgeStyle=orthogonalEdgeStyle;rounded=1;endArrow=classic;html=1;", Some(valid), Some(process.clone()), None, None);
    m.add_edge("Save", "edgeStyle=orthogonalEdgeStyle;rounded=1;startArrow=classic;endArrow=classic;dashed=1;html=1;", Some(process.clone()), Some(db), None, None);
    m.add_edge("", "edgeStyle=orthogonalEdgeStyle;rounded=1;endArrow=classic;html=1;", Some(process), Some(done), None, None);

    doc.pages.push(Page::new("page-2", "Notes"));
    doc.pages[1].model.add_vertex(
        "Design Notes",
        "text;html=1;fontSize=20;fontStyle=1;align=left;",
        60.0, 40.0, 220.0, 40.0,
    );
    doc.pages[1].model.add_vertex(
        "Multi-page .drawio documents are supported.\nUse the tabs below to switch, add, rename, or delete pages.",
        "rounded=1;whiteSpace=wrap;html=1;fillColor=#f5f5f5;strokeColor=#666666;align=left;spacing=10;",
        60.0, 95.0, 420.0, 80.0,
    );

    doc
}

fn build_architecture() -> Document {
    let mut doc = Document::new_blank();
    let m = &mut doc.pages[0].model;
    m.page_width = 1169.0;
    m.page_height = 827.0;

    let _bg_zone = m.add_vertex(
        "Backend Cluster",
        "swimlane;whiteSpace=wrap;html=1;startSize=28;fillColor=#f5f5f5;strokeColor=#999999;",
        280.0, 120.0, 500.0, 340.0,
    );
    let user = m.add_vertex(
        "End User",
        "shape=umlActor;verticalLabelPosition=bottom;verticalAlign=top;html=1;",
        70.0, 240.0, 45.0, 80.0,
    );
    let cloud = m.add_vertex(
        "CDN / Edge",
        "ellipse;shape=cloud;whiteSpace=wrap;html=1;fillColor=#dae8fc;strokeColor=#6c8ebf;",
        140.0, 235.0, 120.0, 85.0,
    );
    let gw = m.add_vertex(
        "API Gateway",
        "rounded=1;whiteSpace=wrap;html=1;fillColor=#ffe6cc;strokeColor=#d79b00;fontStyle=1;",
        320.0, 250.0, 130.0, 60.0,
    );
    let auth = m.add_vertex(
        "Auth Service",
        "rounded=1;whiteSpace=wrap;html=1;fillColor=#d5e8d4;strokeColor=#82b366;",
        520.0, 175.0, 130.0, 55.0,
    );
    let api = m.add_vertex(
        "Core API",
        "rounded=1;whiteSpace=wrap;html=1;fillColor=#dae8fc;strokeColor=#6c8ebf;",
        520.0, 265.0, 130.0, 55.0,
    );
    let worker = m.add_vertex(
        "Queue Worker",
        "shape=process;whiteSpace=wrap;html=1;fillColor=#fff2cc;strokeColor=#d6b656;",
        520.0, 355.0, 130.0, 55.0,
    );
    let db = m.add_vertex(
        "PostgreSQL",
        "shape=cylinder3;whiteSpace=wrap;html=1;fillColor=#e1d5e7;strokeColor=#9673a6;",
        830.0, 245.0, 95.0, 95.0,
    );

    m.add_edge("HTTPS", "edgeStyle=orthogonalEdgeStyle;endArrow=classic;html=1;", Some(user), Some(cloud.clone()), None, None);
    m.add_edge("", "edgeStyle=orthogonalEdgeStyle;endArrow=classic;html=1;", Some(cloud), Some(gw.clone()), None, None);
    m.add_edge("JWT", "edgeStyle=orthogonalEdgeStyle;rounded=1;endArrow=classic;html=1;", Some(gw.clone()), Some(auth), None, None);
    m.add_edge("RPC", "edgeStyle=orthogonalEdgeStyle;rounded=1;endArrow=classic;html=1;", Some(gw.clone()), Some(api.clone()), None, None);
    m.add_edge("Jobs", "edgeStyle=orthogonalEdgeStyle;rounded=1;dashed=1;endArrow=classic;html=1;", Some(gw), Some(worker), None, None);
    m.add_edge("SQL", "edgeStyle=orthogonalEdgeStyle;rounded=1;endArrow=classic;html=1;", Some(api), Some(db), None, None);

    doc
}

fn build_uml_classes() -> Document {
    let mut doc = Document::new_blank();
    let m = &mut doc.pages[0].model;

    let doc_cls = m.add_vertex(
        "Document\n---\n+ pages: Vec<Page>\n+ compressed: bool\n---\n+ add_page(name)\n+ encode_xml()",
        "swimlane;whiteSpace=wrap;html=1;startSize=28;fillColor=#dae8fc;strokeColor=#6c8ebf;align=left;",
        100.0, 80.0, 190.0, 130.0,
    );
    let page_cls = m.add_vertex(
        "Page\n---\n+ id: String\n+ name: String\n+ model: GraphModel",
        "swimlane;whiteSpace=wrap;html=1;startSize=28;fillColor=#d5e8d4;strokeColor=#82b366;align=left;",
        370.0, 80.0, 190.0, 115.0,
    );
    let cell_cls = m.add_vertex(
        "Cell\n---\n+ id: String\n+ kind: CellKind\n+ value: String\n+ style: CellStyle\n+ geometry: Geometry",
        "swimlane;whiteSpace=wrap;html=1;startSize=28;fillColor=#fff2cc;strokeColor=#d6b656;align=left;",
        370.0, 260.0, 190.0, 145.0,
    );

    m.add_edge(
        "1..*",
        "edgeStyle=orthogonalEdgeStyle;startArrow=diamond;startFill=1;endArrow=open;endFill=0;html=1;",
        Some(doc_cls),
        Some(page_cls.clone()),
        None,
        None,
    );
    m.add_edge(
        "0..*",
        "edgeStyle=orthogonalEdgeStyle;startArrow=diamond;startFill=1;endArrow=open;endFill=0;html=1;",
        Some(page_cls),
        Some(cell_cls),
        None,
        None,
    );

    doc
}
