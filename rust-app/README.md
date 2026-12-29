# Diagrams RS (Rust Native MVP — Phase 1)

Native desktop diagram editor inspired by draw.io's layout and file format, written in pure Rust with **`egui` / `eframe` (OpenGL `glow` backend)** — **no WebView / Electron**.

The original draw.io web codebase in `../src/` is untouched for reference and asset compatibility.

## Workspace Layout

- `crates/drawio-core` — GUI-independent core library:
  - `model.rs` — `Document`, `Page`, `GraphModel`, `Cell`, `CellStyle` (round-trippable, preserves unknown style keys)
  - `codec.rs` — `.drawio` / `.xml` decoder & encoder (both plain `<mxGraphModel>` and compressed `base64(deflateRaw(encodeURIComponent(xml)))`, including `<object>` / `<UserObject>` wrappers)
  - `routing.rs` — anchor points, orthogonal elbow router, straight & cubic Bézier spline connectors, hit testing
  - `shapes.rs` — sidebar shape catalog (`General`, `Misc`, `Flowchart`, `UML / ER`, `Arrows`)
  - `export.rs` — standalone SVG exporter and PNG rasterizer via `resvg` + `tiny-skia`
  - `history.rs` — bounded snapshot Undo/Redo stack
  - `templates.rs` — built-in starter diagrams (`Blank`, `Flowchart`, `System Architecture`, `UML Class Diagram`)
- `crates/drawio-app` (`diagrams-rs` binary) — native desktop UI shell matching draw.io's CSS color tokens (`grapheditor.css`):
  - Header & Menubar (`File`, `Edit`, `View`, `Arrange`, `Extras`, `Help`)
  - Toolbar (Select/Pan/Connect, Undo/Redo, Zoom, Delete, Z-Order, Shadow, Grid, Edge style & Arrowheads)
  - Collapsible left Shapes sidebar with live search & drag-and-drop / click-to-insert miniature previews
  - Infinite canvas with grid, paper sheet & shadow, pan/zoom, marquee multi-select, 8 resize handles, rotation knob, smart alignment guides, hover connection ports, edge endpoint & waypoint dragging, inline double-click text editing, context menu
  - Context-sensitive right Format panel (`Diagram` tab when idle; `Style`, `Text`, `Arrange` tabs when cells are selected)
  - Bottom multi-page tab bar (`+`, rename, duplicate, move, delete) + status readout
  - Light & Dark themes, XML source editor modal, Template picker (also loads real `../src/main/webapp/templates/basic/*.xml` files)

## Build & Run

```bash
cd rust-app
cargo test --workspace
cargo run --release --bin diagrams-rs
# Optionally open a file directly:
cargo run --release --bin diagrams-rs -- ../src/main/webapp/templates/basic/flowchart.xml
```

## Phase 1 Scope Notes

Implemented as Phase 1 Core MVP rather than a full 1:1 port of draw.io's ~696k+ lines of JS and bundled third-party engines (`mermaid`, `plantuml`, `elk`, `libavoid-js`, `vsd`, `gliffy`, `math4`, 70 sidebar stencil libraries, plugins, cloud integrations).
