use std::f32::consts::PI;

use drawio_core::{
    cell_abs_rect, cell_ports, dist_point_to_polyline, hit_test_cell,
    routing::{polyline_midpoint, rotate_point},
    shape_catalog, ArrowHead, Cell, CellKind, ColorScheme, DashStyle, EdgeStyle, GraphModel,
    HAlign, Point, Rect as DRect, ShapeKind, VAlign,
};
use egui::{
    epaint::{CubicBezierShape, PathShape, StrokeKind},
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Key, Painter, Pos2, Rect,
    Sense, Stroke, TextEdit, Vec2,
};

use crate::theme::{to_color32, UiPalette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolMode {
    Select,
    Pan,
    Connect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResizeHandle {
    NW,
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
}

impl ResizeHandle {
    const ALL: &[Self] = &[
        Self::NW,
        Self::N,
        Self::NE,
        Self::E,
        Self::SE,
        Self::S,
        Self::SW,
        Self::W,
    ];

    fn cursor(self) -> CursorIcon {
        match self {
            Self::NW | Self::SE => CursorIcon::ResizeNwSe,
            Self::NE | Self::SW => CursorIcon::ResizeNeSw,
            Self::N | Self::S => CursorIcon::ResizeVertical,
            Self::E | Self::W => CursorIcon::ResizeHorizontal,
        }
    }

    fn pos_on_rect(self, r: DRect) -> Point {
        match self {
            Self::NW => Point::new(r.left(), r.top()),
            Self::N => Point::new(r.center().x, r.top()),
            Self::NE => Point::new(r.right(), r.top()),
            Self::E => Point::new(r.right(), r.center().y),
            Self::SE => Point::new(r.right(), r.bottom()),
            Self::S => Point::new(r.center().x, r.bottom()),
            Self::SW => Point::new(r.left(), r.bottom()),
            Self::W => Point::new(r.left(), r.center().y),
        }
    }
}

#[derive(Debug, Clone)]
enum DragAction {
    Pan {
        start_screen: Pos2,
        start_pan: Vec2,
    },
    Move {
        start_world: Point,
        origins: Vec<(String, Point)>,
        pushed_undo: bool,
    },
    Resize {
        id: String,
        handle: ResizeHandle,
        orig: DRect,
        pushed_undo: bool,
    },
    Rotate {
        id: String,
        center: Point,
        pushed_undo: bool,
    },
    Marquee {
        start_world: Point,
        current_world: Point,
        additive: bool,
    },
    Connect {
        source_id: String,
        source_rel: (f32, f32),
        current_world: Point,
        target_id: Option<String>,
        target_rel: Option<(f32, f32)>,
    },
    EdgeEndpoint {
        edge_id: String,
        is_source: bool,
        current_world: Point,
        pushed_undo: bool,
    },
    Waypoint {
        edge_id: String,
        index: usize,
        pushed_undo: bool,
    },
}

/// Interactive infinite canvas state.
pub struct CanvasState {
    pub pan: Vec2,
    pub zoom: f32,
    pub tool: ToolMode,
    pub show_connection_points: bool,
    pub cursor_world: Point,
    pub hovered_vertex: Option<String>,
    pub default_edge_style: EdgeStyle,
    pub default_end_arrow: ArrowHead,
    pub editing_id: Option<String>,
    pub editing_text: String,
    pub editing_focus_req: bool,
    drag: Option<DragAction>,
    guides_x: Vec<f32>,
    guides_y: Vec<f32>,
    pub pending_drop_template: Option<usize>,
    initialized_view: bool,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            pan: Vec2::new(60.0, 40.0),
            zoom: 1.0,
            tool: ToolMode::Select,
            show_connection_points: true,
            cursor_world: Point::default(),
            hovered_vertex: None,
            default_edge_style: EdgeStyle::Orthogonal,
            default_end_arrow: ArrowHead::Classic,
            editing_id: None,
            editing_text: String::new(),
            editing_focus_req: false,
            drag: None,
            guides_x: Vec::new(),
            guides_y: Vec::new(),
            pending_drop_template: None,
            initialized_view: false,
        }
    }
}

impl CanvasState {
    pub fn world_to_screen(&self, canvas_rect: Rect, p: Point) -> Pos2 {
        Pos2::new(
            canvas_rect.left() + self.pan.x + p.x * self.zoom,
            canvas_rect.top() + self.pan.y + p.y * self.zoom,
        )
    }

    pub fn screen_to_world(&self, canvas_rect: Rect, p: Pos2) -> Point {
        Point::new(
            (p.x - canvas_rect.left() - self.pan.x) / self.zoom,
            (p.y - canvas_rect.top() - self.pan.y) / self.zoom,
        )
    }

    pub fn rect_to_screen(&self, canvas_rect: Rect, r: DRect) -> Rect {
        Rect::from_min_max(
            self.world_to_screen(canvas_rect, Point::new(r.left(), r.top())),
            self.world_to_screen(canvas_rect, Point::new(r.right(), r.bottom())),
        )
    }

    pub fn zoom_around(&mut self, canvas_rect: Rect, screen_anchor: Pos2, factor: f32) {
        let old = self.zoom;
        let next = (old * factor).clamp(0.15, 5.0);
        if (next - old).abs() < 0.0001 {
            return;
        }
        let w = self.screen_to_world(canvas_rect, screen_anchor);
        self.zoom = next;
        self.pan.x = screen_anchor.x - canvas_rect.left() - w.x * self.zoom;
        self.pan.y = screen_anchor.y - canvas_rect.top() - w.y * self.zoom;
    }

    pub fn fit_to_model(&mut self, canvas_rect: Rect, model: &GraphModel) {
        let content = model
            .drawable_bounds()
            .map(|b| b.expand(50.0))
            .unwrap_or_else(|| DRect::new(0.0, 0.0, model.page_width, model.page_height));
        let zw = (canvas_rect.width() - 40.0) / content.w.max(1.0);
        let zh = (canvas_rect.height() - 40.0) / content.h.max(1.0);
        self.zoom = zw.min(zh).clamp(0.25, 2.0);
        let cx = content.center();
        self.pan.x = canvas_rect.width() * 0.5 - cx.x * self.zoom;
        self.pan.y = canvas_rect.height() * 0.5 - cx.y * self.zoom;
    }

    pub fn start_editing(&mut self, model: &GraphModel, id: &str) {
        if let Some(cell) = model.cell(id) {
            self.editing_id = Some(id.to_string());
            self.editing_text = cell.plain_label();
            self.editing_focus_req = true;
        }
    }

    pub fn commit_editing(&mut self, model: &mut GraphModel) -> bool {
        let Some(id) = self.editing_id.take() else {
            return false;
        };
        if let Some(cell) = model.cell_mut(&id) {
            let old = cell.plain_label();
            if old != self.editing_text {
                cell.set_plain_label(&self.editing_text);
                return true;
            }
        }
        false
    }

    pub fn cancel_editing(&mut self) {
        self.editing_id = None;
        self.editing_text.clear();
    }
}

/// Output actions triggered by canvas context menu or editing mutations.
#[derive(Default)]
pub struct CanvasEvents {
    pub changed: bool,
    pub request_context_action: Option<ContextAction>,
}

#[derive(Debug, Clone, Copy)]
pub enum ContextAction {
    EditText,
    Duplicate,
    Cut,
    Copy,
    Paste,
    Delete,
    BringFront,
    SendBack,
    BringForward,
    SendBackward,
    SelectAll,
    ClearWaypoints,
    ResetStyle,
    FitView,
}

#[allow(clippy::too_many_arguments)]
pub fn show_canvas(
    ui: &mut egui::Ui,
    canvas: &mut CanvasState,
    model: &mut GraphModel,
    selection: &mut Vec<String>,
    palette: &UiPalette,
    push_undo: &mut dyn FnMut(),
    has_clipboard: bool,
) -> CanvasEvents {
    let mut events = CanvasEvents::default();
    let avail = ui.available_size();
    let (canvas_rect, response) =
        ui.allocate_exact_size(avail, Sense::click_and_drag());

    if !canvas.initialized_view && canvas_rect.width() > 100.0 {
        canvas.initialized_view = true;
        canvas.fit_to_model(canvas_rect, model);
    }

    let pointer_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
    let space_down = ui.input(|i| i.key_down(Key::Space));
    let shift_down = ui.input(|i| i.modifiers.shift);
    let ctrl_down = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);

    // Track cursor world coords
    if let Some(sp) = pointer_pos
        && canvas_rect.contains(sp)
    {
        canvas.cursor_world = canvas.screen_to_world(canvas_rect, sp);
    }

    // Drop shape dragged from sidebar
    if let Some(tpl_idx) = canvas.pending_drop_template {
        let released = ui.input(|i| i.pointer.any_released());
        if released {
            canvas.pending_drop_template = None;
            if let Some(sp) = pointer_pos
                && canvas_rect.contains(sp)
            {
                let catalog = shape_catalog();
                if let Some(tpl) = catalog.get(tpl_idx) {
                    push_undo();
                    let wp = canvas.screen_to_world(canvas_rect, sp);
                    let snap = if model.grid { model.grid_size } else { 1.0 };
                    let sx = ((wp.x - tpl.width * 0.5) / snap).round() * snap;
                    let sy = ((wp.y - tpl.height * 0.5) / snap).round() * snap;
                    let id = if tpl.is_edge {
                        let p1 = Point::new(sx, sy + tpl.height * 0.5);
                        let p2 = Point::new(sx + tpl.width, sy + tpl.height * 0.5);
                        model.add_edge(tpl.default_value, tpl.style, None, None, Some(p1), Some(p2))
                    } else {
                        model.add_vertex(
                            tpl.default_value,
                            tpl.style,
                            sx,
                            sy,
                            tpl.width,
                            tpl.height,
                        )
                    };
                    selection.clear();
                    selection.push(id);
                    events.changed = true;
                }
            }
        }
    }

    // Wheel zoom / scroll pan
    if response.hovered() && canvas.editing_id.is_none() {
        let (scroll, zoom_delta) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        if (zoom_delta - 1.0).abs() > 0.001 {
            let anchor = pointer_pos.unwrap_or(canvas_rect.center());
            canvas.zoom_around(canvas_rect, anchor, zoom_delta);
        } else if ctrl_down && scroll.y.abs() > 0.1 {
            let anchor = pointer_pos.unwrap_or(canvas_rect.center());
            let factor = (1.0 + scroll.y * 0.0025).clamp(0.75, 1.35);
            canvas.zoom_around(canvas_rect, anchor, factor);
        } else if scroll.length_sq() > 0.01 {
            canvas.pan += scroll;
        }
    }

    // Handle pointer interactions (only when not editing text)
    if canvas.editing_id.is_none() {
        handle_pointer_interactions(
            ui,
            &response,
            canvas_rect,
            canvas,
            model,
            selection,
            space_down,
            shift_down,
            push_undo,
            &mut events,
        );
    }

    // Rendering
    let painter = ui.painter_at(canvas_rect);
    painter.rect_filled(canvas_rect, CornerRadius::ZERO, palette.workspace_bg);

    // Paper sheet
    if model.page_view {
        let pr = canvas.rect_to_screen(
            canvas_rect,
            DRect::new(0.0, 0.0, model.page_width, model.page_height),
        );
        // Drop shadow matching draw.io
        painter.rect_filled(
            pr.translate(Vec2::new(4.0, 5.0)),
            CornerRadius::ZERO,
            palette.paper_shadow,
        );
        let paper_bg = model
            .background
            .as_deref()
            .and_then(drawio_core::Rgba::parse)
            .map(to_color32)
            .unwrap_or(palette.paper_bg);
        painter.rect(
            pr,
            CornerRadius::ZERO,
            paper_bg,
            Stroke::new(1.0, palette.border),
            StrokeKind::Middle,
        );
    }

    // Grid
    if model.grid {
        draw_grid(&painter, canvas_rect, canvas, model.grid_size, palette);
    }

    // Edges first or in cell order (draw.io draws in z-order)
    for cell in &model.cells {
        if !cell.visible || !cell.is_drawable() {
            continue;
        }
        match cell.kind {
            CellKind::Edge => draw_edge(&painter, canvas_rect, canvas, model, cell, palette),
            CellKind::Vertex => {
                if let Some(r) = cell_abs_rect(model, &cell.id) {
                    draw_vertex(
                        &painter,
                        canvas_rect,
                        canvas,
                        model,
                        cell,
                        r,
                        palette,
                        canvas.editing_id.as_deref() == Some(cell.id.as_str()),
                    );
                }
            }
            _ => {}
        }
    }

    // Smart alignment guides
    for gx in &canvas.guides_x {
        let x = canvas.world_to_screen(canvas_rect, Point::new(*gx, 0.0)).x;
        painter.line_segment(
            [Pos2::new(x, canvas_rect.top()), Pos2::new(x, canvas_rect.bottom())],
            Stroke::new(1.0, palette.guide),
        );
    }
    for gy in &canvas.guides_y {
        let y = canvas.world_to_screen(canvas_rect, Point::new(0.0, *gy)).y;
        painter.line_segment(
            [Pos2::new(canvas_rect.left(), y), Pos2::new(canvas_rect.right(), y)],
            Stroke::new(1.0, palette.guide),
        );
    }

    // Selection overlay & handles
    draw_selection_overlay(&painter, canvas_rect, canvas, model, selection, palette);

    // Connection ports on hovered vertex (when connect tool or hovering)
    if canvas.show_connection_points || canvas.tool == ToolMode::Connect {
        let show_for = match &canvas.drag {
            Some(DragAction::Connect { .. }) => canvas.hovered_vertex.clone(),
            None => canvas.hovered_vertex.clone(),
            _ => None,
        };
        if let Some(hid) = show_for
            && let Some(r) = cell_abs_rect(model, &hid)
        {
            for port in cell_ports(r) {
                let sp = canvas.world_to_screen(canvas_rect, port);
                painter.circle(
                    sp,
                    4.5,
                    Color32::WHITE,
                    Stroke::new(1.5, palette.port_idle),
                );
            }
        }
    }

    // Live edge preview while dragging from a port
    if let Some(DragAction::Connect {
        source_id,
        source_rel,
        current_world,
        target_id,
        target_rel,
    }) = &canvas.drag
        && let Some(sr) = cell_abs_rect(model, source_id)
    {
        let start = Point::new(sr.x + sr.w * source_rel.0, sr.y + sr.h * source_rel.1);
        let end = if let (Some(tid), Some((rx, ry))) = (target_id, target_rel)
            && let Some(tr) = cell_abs_rect(model, tid)
        {
            Point::new(tr.x + tr.w * rx, tr.y + tr.h * ry)
        } else {
            *current_world
        };
        let sp = canvas.world_to_screen(canvas_rect, start);
        let ep = canvas.world_to_screen(canvas_rect, end);
        painter.line_segment([sp, ep], Stroke::new(1.8, palette.port_active));
        draw_arrowhead(
            &painter,
            sp,
            ep,
            canvas.default_end_arrow,
            true,
            8.0,
            palette.port_active,
            palette.port_active,
        );
        if let Some(tid) = target_id
            && let Some(tr) = cell_abs_rect(model, tid)
        {
            let scr = canvas.rect_to_screen(canvas_rect, tr);
            painter.rect_stroke(
                scr.expand(2.0),
                CornerRadius::same(3),
                Stroke::new(2.0, palette.port_active),
                StrokeKind::Outside,
            );
            painter.circle_filled(ep, 5.5, palette.port_active);
        }
    }

    // Marquee selection box
    if let Some(DragAction::Marquee {
        start_world,
        current_world,
        ..
    }) = &canvas.drag
    {
        let mr = DRect::from_two_points(*start_world, *current_world);
        let scr = canvas.rect_to_screen(canvas_rect, mr);
        painter.rect(
            scr,
            CornerRadius::ZERO,
            palette.selection_fill,
            Stroke::new(1.0, palette.selection),
            StrokeKind::Inside,
        );
    }

    // Ghost preview when dragging from sidebar
    if let Some(tpl_idx) = canvas.pending_drop_template
        && let Some(sp) = pointer_pos
        && canvas_rect.contains(sp)
        && let Some(tpl) = shape_catalog().get(tpl_idx)
    {
        let gr = Rect::from_center_size(
            sp,
            Vec2::new(tpl.width * canvas.zoom, tpl.height * canvas.zoom),
        );
        painter.rect(
            gr,
            CornerRadius::same(3),
            palette.selection_fill,
            Stroke::new(1.2, palette.selection),
            StrokeKind::Inside,
        );
    }

    // Inline text editor floating over active cell
    if let Some(edit_id) = canvas.editing_id.clone() {
        let overlay_rect = if let Some(cell) = model.cell(&edit_id) {
            match cell.kind {
                CellKind::Vertex => cell_abs_rect(model, &edit_id)
                    .map(|r| canvas.rect_to_screen(canvas_rect, r).expand(4.0)),
                CellKind::Edge => {
                    let pts = drawio_core::route_edge(model, cell);
                    let mid = polyline_midpoint(&pts);
                    let mp = canvas.world_to_screen(canvas_rect, mid);
                    Some(Rect::from_center_size(mp, Vec2::new(160.0, 44.0)))
                }
                _ => None,
            }
        } else {
            None
        };

        if let Some(er) = overlay_rect {
            let mut commit = false;
            let mut cancel = false;
            egui::Area::new(egui::Id::unique("inline_label_editor"))
                .fixed_pos(er.min)
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(palette.field_bg)
                        .stroke(Stroke::new(1.5, palette.selection))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(4.0)
                        .show(ui, |ui| {
                            let te = TextEdit::multiline(&mut canvas.editing_text)
                                .desired_width(er.width().max(110.0))
                                .desired_rows(2)
                                .frame(egui::Frame::NONE);
                            let resp = ui.add(te);
                            if canvas.editing_focus_req {
                                resp.request_focus();
                                canvas.editing_focus_req = false;
                            }
                            let enter_commit = ui.input(|i| {
                                i.key_pressed(Key::Enter) && (i.modifiers.ctrl || i.modifiers.command)
                            });
                            if enter_commit || resp.lost_focus() {
                                commit = true;
                            }
                            if ui.input(|i| i.key_pressed(Key::Escape)) {
                                cancel = true;
                            }
                        });
                });
            if cancel {
                canvas.cancel_editing();
            } else if commit {
                push_undo();
                if canvas.commit_editing(model) {
                    events.changed = true;
                }
            }
        }
    }

    // Right-click context menu
    response.context_menu(|ui| {
        let has_sel = !selection.is_empty();
        let has_edge_sel = selection
            .iter()
            .any(|id| model.cell(id).is_some_and(|c| c.kind == CellKind::Edge));
        if ui.add_enabled(has_sel, egui::Button::new("Edit Text  (F2)")).clicked() {
            events.request_context_action = Some(ContextAction::EditText);
            ui.close();
        }
        ui.separator();
        if ui.add_enabled(has_sel, egui::Button::new("Cut  (Ctrl+X)")).clicked() {
            events.request_context_action = Some(ContextAction::Cut);
            ui.close();
        }
        if ui.add_enabled(has_sel, egui::Button::new("Copy  (Ctrl+C)")).clicked() {
            events.request_context_action = Some(ContextAction::Copy);
            ui.close();
        }
        if ui.add_enabled(has_clipboard, egui::Button::new("Paste  (Ctrl+V)")).clicked() {
            events.request_context_action = Some(ContextAction::Paste);
            ui.close();
        }
        if ui.add_enabled(has_sel, egui::Button::new("Duplicate  (Ctrl+D)")).clicked() {
            events.request_context_action = Some(ContextAction::Duplicate);
            ui.close();
        }
        if ui.add_enabled(has_sel, egui::Button::new("Delete  (Del)")).clicked() {
            events.request_context_action = Some(ContextAction::Delete);
            ui.close();
        }
        ui.separator();
        if ui.add_enabled(has_sel, egui::Button::new("Bring to Front")).clicked() {
            events.request_context_action = Some(ContextAction::BringFront);
            ui.close();
        }
        if ui.add_enabled(has_sel, egui::Button::new("Send to Back")).clicked() {
            events.request_context_action = Some(ContextAction::SendBack);
            ui.close();
        }
        if ui.add_enabled(has_sel, egui::Button::new("Bring Forward")).clicked() {
            events.request_context_action = Some(ContextAction::BringForward);
            ui.close();
        }
        if ui.add_enabled(has_sel, egui::Button::new("Send Backward")).clicked() {
            events.request_context_action = Some(ContextAction::SendBackward);
            ui.close();
        }
        if has_edge_sel {
            ui.separator();
            if ui.button("Clear Waypoints").clicked() {
                events.request_context_action = Some(ContextAction::ClearWaypoints);
                ui.close();
            }
        }
        if has_sel {
            ui.separator();
            if ui.button("Reset Style").clicked() {
                events.request_context_action = Some(ContextAction::ResetStyle);
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Select All  (Ctrl+A)").clicked() {
            events.request_context_action = Some(ContextAction::SelectAll);
            ui.close();
        }
        if ui.button("Fit View").clicked() {
            events.request_context_action = Some(ContextAction::FitView);
            ui.close();
        }
    });

    events
}

#[allow(clippy::too_many_arguments)]
fn handle_pointer_interactions(
    ui: &egui::Ui,
    response: &egui::Response,
    canvas_rect: Rect,
    canvas: &mut CanvasState,
    model: &mut GraphModel,
    selection: &mut Vec<String>,
    space_down: bool,
    shift_down: bool,
    push_undo: &mut dyn FnMut(),
    events: &mut CanvasEvents,
) {
    let pointer_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
    let middle_pressed = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Middle));
    let primary_pressed = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary));
    let primary_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary));
    let primary_released = ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary));
    let middle_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Middle));

    let in_canvas = pointer_pos.is_some_and(|p| canvas_rect.contains(p));
    let world_pos = pointer_pos.map(|sp| canvas.screen_to_world(canvas_rect, sp));

    // Update hover vertex for connection ports
    if let Some(wp) = world_pos
        && in_canvas
    {
        canvas.hovered_vertex = model
            .cells
            .iter()
            .rev()
            .find(|c| {
                c.kind == CellKind::Vertex
                    && c.visible
                    && c.connectable
                    && cell_abs_rect(model, &c.id).is_some_and(|r| r.expand(12.0 / canvas.zoom).contains(wp))
            })
            .map(|c| c.id.clone());
    } else {
        canvas.hovered_vertex = None;
    }

    // Cursor icon feedback
    if response.hovered() {
        if space_down || canvas.tool == ToolMode::Pan || matches!(canvas.drag, Some(DragAction::Pan { .. })) {
            ui.ctx().set_cursor_icon(if primary_down || middle_down {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
        } else if canvas.tool == ToolMode::Connect {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        } else if let Some(sp) = pointer_pos
            && selection.len() == 1
            && let Some(r) = cell_abs_rect(model, &selection[0])
        {
            for h in ResizeHandle::ALL {
                let hp = canvas.world_to_screen(canvas_rect, h.pos_on_rect(r));
                if hp.distance(sp) <= 7.0 {
                    ui.ctx().set_cursor_icon(h.cursor());
                    break;
                }
            }
        }
    }

    // Double-click to edit label
    if response.double_clicked()
        && let Some(wp) = world_pos
    {
        if let Some(id) = hit_test_cell(model, wp, 7.0 / canvas.zoom) {
            selection.clear();
            selection.push(id.clone());
            canvas.start_editing(model, &id);
            return;
        } else {
            // Double-click blank canvas creates a Text cell right there (just like draw.io!)
            push_undo();
            let id = model.add_vertex(
                "Text",
                "text;html=1;align=left;verticalAlign=top;whiteSpace=wrap;",
                wp.x - 10.0,
                wp.y - 10.0,
                100.0,
                30.0,
            );
            selection.clear();
            selection.push(id.clone());
            canvas.start_editing(model, &id);
            events.changed = true;
            return;
        }
    }

    // Start pan with middle mouse
    if middle_pressed
        && in_canvas
        && let Some(sp) = pointer_pos
    {
        canvas.drag = Some(DragAction::Pan {
            start_screen: sp,
            start_pan: canvas.pan,
        });
        return;
    }

    // Start primary action
    if primary_pressed && in_canvas && response.hovered()
        && let (Some(sp), Some(wp)) = (pointer_pos, world_pos)
    {
        if space_down || canvas.tool == ToolMode::Pan {
            canvas.drag = Some(DragAction::Pan {
                start_screen: sp,
                start_pan: canvas.pan,
            });
            return;
        }

        // 1. Check active selection handles (rotate, resize, edge endpoints, waypoints)
        if selection.len() == 1 && canvas.tool == ToolMode::Select {
            let sid = selection[0].clone();
            if let Some(cell) = model.cell(&sid).cloned() {
                if cell.kind == CellKind::Vertex && !cell.locked
                    && let Some(r) = cell_abs_rect(model, &sid)
                {
                    let rot = cell.style.rotation_deg();
                    let top_mid = Point::new(r.center().x, r.top());
                    let knob_w = rotate_point(
                        Point::new(top_mid.x, top_mid.y - 24.0 / canvas.zoom),
                        r.center(),
                        rot,
                    );
                    if canvas.world_to_screen(canvas_rect, knob_w).distance(sp) <= 8.0 {
                        canvas.drag = Some(DragAction::Rotate {
                            id: sid,
                            center: r.center(),
                            pushed_undo: false,
                        });
                        return;
                    }
                    for h in ResizeHandle::ALL {
                        let hp = rotate_point(h.pos_on_rect(r), r.center(), rot);
                        if canvas.world_to_screen(canvas_rect, hp).distance(sp) <= 7.5 {
                            canvas.drag = Some(DragAction::Resize {
                                id: sid,
                                handle: *h,
                                orig: r,
                                pushed_undo: false,
                            });
                            return;
                        }
                    }
                } else if cell.kind == CellKind::Edge {
                    let (start, end) = drawio_core::edge_endpoints(model, &cell);
                    if canvas.world_to_screen(canvas_rect, start).distance(sp) <= 8.5 {
                        canvas.drag = Some(DragAction::EdgeEndpoint {
                            edge_id: sid,
                            is_source: true,
                            current_world: wp,
                            pushed_undo: false,
                        });
                        return;
                    }
                    if canvas.world_to_screen(canvas_rect, end).distance(sp) <= 8.5 {
                        canvas.drag = Some(DragAction::EdgeEndpoint {
                            edge_id: sid,
                            is_source: false,
                            current_world: wp,
                            pushed_undo: false,
                        });
                        return;
                    }
                    for (idx, wpt) in cell.geometry.points.iter().enumerate() {
                        if canvas.world_to_screen(canvas_rect, *wpt).distance(sp) <= 8.0 {
                            canvas.drag = Some(DragAction::Waypoint {
                                edge_id: sid,
                                index: idx,
                                pushed_undo: false,
                            });
                            return;
                        }
                    }
                    // Drag midpoint of an edge without waypoints inserts a waypoint
                    let pts = drawio_core::route_edge(model, &cell);
                    let mid = polyline_midpoint(&pts);
                    if canvas.world_to_screen(canvas_rect, mid).distance(sp) <= 8.5 {
                        push_undo();
                        if let Some(ec) = model.cell_mut(&sid) {
                            ec.geometry.points.push(mid);
                            let idx = ec.geometry.points.len() - 1;
                            canvas.drag = Some(DragAction::Waypoint {
                                edge_id: sid,
                                index: idx,
                                pushed_undo: true,
                            });
                        }
                        events.changed = true;
                        return;
                    }
                }
            }
        }

        // 2. Check connection ports on hovered vertex
        if (canvas.show_connection_points || canvas.tool == ToolMode::Connect)
            && let Some(hid) = canvas.hovered_vertex.clone()
            && let Some(r) = cell_abs_rect(model, &hid)
        {
            let ports = cell_ports(r);
            let rels = [(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)];
            for (pt, rel) in ports.iter().zip(rels.iter()) {
                if canvas.world_to_screen(canvas_rect, *pt).distance(sp) <= 8.5 {
                    canvas.drag = Some(DragAction::Connect {
                        source_id: hid,
                        source_rel: *rel,
                        current_world: wp,
                        target_id: None,
                        target_rel: None,
                    });
                    return;
                }
            }
            if canvas.tool == ToolMode::Connect && r.contains(wp) {
                canvas.drag = Some(DragAction::Connect {
                    source_id: hid,
                    source_rel: (0.5, 0.5),
                    current_world: wp,
                    target_id: None,
                    target_rel: None,
                });
                return;
            }
        }

        // 3. Hit-test cell to select / move
        if let Some(hit_id) = hit_test_cell(model, wp, 7.0 / canvas.zoom) {
            if shift_down {
                if let Some(pos) = selection.iter().position(|id| id == &hit_id) {
                    selection.remove(pos);
                } else {
                    selection.push(hit_id.clone());
                }
            } else if !selection.contains(&hit_id) {
                selection.clear();
                selection.push(hit_id.clone());
            }
            let origins: Vec<(String, Point)> = selection
                .iter()
                .filter_map(|id| {
                    let c = model.cell(id)?;
                    if c.kind == CellKind::Vertex && !c.locked {
                        Some((id.clone(), Point::new(c.geometry.x, c.geometry.y)))
                    } else {
                        None
                    }
                })
                .collect();
            if !origins.is_empty() {
                canvas.drag = Some(DragAction::Move {
                    start_world: wp,
                    origins,
                    pushed_undo: false,
                });
            }
        } else {
            // 4. Empty space: marquee selection
            if !shift_down {
                selection.clear();
            }
            canvas.drag = Some(DragAction::Marquee {
                start_world: wp,
                current_world: wp,
                additive: shift_down,
            });
        }
    }

    // Active drag update
    canvas.guides_x.clear();
    canvas.guides_y.clear();
    if let Some(mut drag) = canvas.drag.take() {
        let mut keep = true;
        match &mut drag {
            DragAction::Pan {
                start_screen,
                start_pan,
            } => {
                if let Some(sp) = pointer_pos
                    && (primary_down || middle_down)
                {
                    canvas.pan = *start_pan + (sp - *start_screen);
                } else {
                    keep = false;
                }
            }
            DragAction::Move {
                start_world,
                origins,
                pushed_undo,
            } => {
                if primary_down
                    && let Some(wp) = world_pos
                {
                    let mut dx = wp.x - start_world.x;
                    let mut dy = wp.y - start_world.y;
                    if dx.abs() > 1.0 || dy.abs() > 1.0 {
                        if !*pushed_undo {
                            push_undo();
                            *pushed_undo = true;
                        }
                        if model.grid && !shift_down {
                            let gs = model.grid_size;
                            if let Some((_, o0)) = origins.first() {
                                dx = ((o0.x + dx) / gs).round() * gs - o0.x;
                                dy = ((o0.y + dy) / gs).round() * gs - o0.y;
                            }
                        }
                        // Smart alignment guides against unselected vertices
                        if model.guides && origins.len() == 1 {
                            let (mid, orig) = &origins[0];
                            if let Some(moving_w) = model.cell(mid).map(|c| (c.geometry.width, c.geometry.height)) {
                                let mr = DRect::new(orig.x + dx, orig.y + dy, moving_w.0, moving_w.1);
                                let tol = 5.0 / canvas.zoom;
                                for other in &model.cells {
                                    if other.kind != CellKind::Vertex || !other.visible || other.id == *mid {
                                        continue;
                                    }
                                    if let Some(or) = cell_abs_rect(model, &other.id) {
                                        for (mv, ov) in [
                                            (mr.left(), or.left()),
                                            (mr.center().x, or.center().x),
                                            (mr.right(), or.right()),
                                        ] {
                                            if (mv - ov).abs() < tol {
                                                dx += ov - mv;
                                                canvas.guides_x.push(ov);
                                                break;
                                            }
                                        }
                                        for (mv, ov) in [
                                            (mr.top(), or.top()),
                                            (mr.center().y, or.center().y),
                                            (mr.bottom(), or.bottom()),
                                        ] {
                                            if (mv - ov).abs() < tol {
                                                dy += ov - mv;
                                                canvas.guides_y.push(ov);
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        for (id, o) in origins.iter() {
                            if let Some(c) = model.cell_mut(id) {
                                c.geometry.x = o.x + dx;
                                c.geometry.y = o.y + dy;
                            }
                        }
                        events.changed = true;
                    }
                } else {
                    keep = false;
                }
            }
            DragAction::Resize {
                id,
                handle,
                orig,
                pushed_undo,
            } => {
                if primary_down
                    && let Some(wp) = world_pos
                {
                    if !*pushed_undo {
                        push_undo();
                        *pushed_undo = true;
                    }
                    let snap = if model.grid { model.grid_size } else { 1.0 };
                    let wx = (wp.x / snap).round() * snap;
                    let wy = (wp.y / snap).round() * snap;
                    let mut x = orig.x;
                    let mut y = orig.y;
                    let mut w = orig.w;
                    let mut h = orig.h;
                    let min_s = 16.0;
                    match handle {
                        ResizeHandle::E | ResizeHandle::NE | ResizeHandle::SE => {
                            w = (wx - orig.x).max(min_s);
                        }
                        ResizeHandle::W | ResizeHandle::NW | ResizeHandle::SW => {
                            let right = orig.right();
                            x = wx.min(right - min_s);
                            w = right - x;
                        }
                        _ => {}
                    }
                    match handle {
                        ResizeHandle::S | ResizeHandle::SE | ResizeHandle::SW => {
                            h = (wy - orig.y).max(min_s);
                        }
                        ResizeHandle::N | ResizeHandle::NE | ResizeHandle::NW => {
                            let bot = orig.bottom();
                            y = wy.min(bot - min_s);
                            h = bot - y;
                        }
                        _ => {}
                    }
                    if shift_down {
                        let aspect = orig.w / orig.h.max(1.0);
                        h = (w / aspect).max(min_s);
                    }
                    if let Some(c) = model.cell_mut(id) {
                        c.geometry.x = x;
                        c.geometry.y = y;
                        c.geometry.width = w;
                        c.geometry.height = h;
                    }
                    events.changed = true;
                } else {
                    keep = false;
                }
            }
            DragAction::Rotate {
                id,
                center,
                pushed_undo,
            } => {
                if primary_down
                    && let Some(wp) = world_pos
                {
                    if !*pushed_undo {
                        push_undo();
                        *pushed_undo = true;
                    }
                    let mut deg = (wp.y - center.y).atan2(wp.x - center.x).to_degrees() + 90.0;
                    if shift_down {
                        deg = (deg / 15.0).round() * 15.0;
                    }
                    if let Some(c) = model.cell_mut(id) {
                        c.style.set("rotation", format!("{}", deg.round()));
                    }
                    events.changed = true;
                } else {
                    keep = false;
                }
            }
            DragAction::Marquee {
                start_world,
                current_world,
                additive,
            } => {
                if primary_down
                    && let Some(wp) = world_pos
                {
                    *current_world = wp;
                } else {
                    let mr = DRect::from_two_points(*start_world, *current_world);
                    if mr.w > 3.0 || mr.h > 3.0 {
                        if !*additive {
                            selection.clear();
                        }
                        for c in &model.cells {
                            if !c.visible || c.kind != CellKind::Vertex {
                                continue;
                            }
                            if let Some(r) = cell_abs_rect(model, &c.id)
                                && mr.intersects(r)
                                && !selection.contains(&c.id)
                            {
                                selection.push(c.id.clone());
                            }
                        }
                    }
                    keep = false;
                }
            }
            DragAction::Connect {
                source_id,
                source_rel,
                current_world,
                target_id,
                target_rel,
            } => {
                if let Some(wp) = world_pos {
                    *current_world = wp;
                    *target_id = None;
                    *target_rel = None;
                    // Snap to hovered target vertex & nearest cardinal port
                    if let Some(tid) = model
                        .cells
                        .iter()
                        .rev()
                        .find(|c| {
                            c.kind == CellKind::Vertex
                                && c.visible
                                && c.id != *source_id
                                && c.connectable
                                && cell_abs_rect(model, &c.id)
                                    .is_some_and(|r| r.expand(12.0).contains(wp))
                        })
                        .map(|c| c.id.clone())
                        && let Some(tr) = cell_abs_rect(model, &tid)
                    {
                        let ports = cell_ports(tr);
                        let rels = [(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)];
                        let mut best = (0usize, f32::INFINITY);
                        for (i, pt) in ports.iter().enumerate() {
                            let d = pt.dist(wp);
                            if d < best.1 {
                                best = (i, d);
                            }
                        }
                        *target_id = Some(tid);
                        *target_rel = Some(rels[best.0]);
                    }
                }
                if primary_released || !primary_down {
                    if let Some(wp) = world_pos {
                        let start_sr = cell_abs_rect(model, source_id);
                        let min_drag = start_sr
                            .map(|r| Point::new(r.x + r.w * source_rel.0, r.y + r.h * source_rel.1).dist(wp))
                            .unwrap_or(100.0);
                        if min_drag > 12.0 || target_id.is_some() {
                            push_undo();
                            let mut style = format!(
                                "edgeStyle={};rounded=1;endArrow={};html=1;exitX={:.2};exitY={:.2};",
                                match canvas.default_edge_style {
                                    EdgeStyle::Straight => "none",
                                    EdgeStyle::Orthogonal => "orthogonalEdgeStyle",
                                    EdgeStyle::Curved => "orthogonalEdgeStyle;curved=1",
                                },
                                canvas.default_end_arrow.as_str(),
                                source_rel.0,
                                source_rel.1
                            );
                            if let Some((rx, ry)) = target_rel {
                                style.push_str(&format!("entryX={rx:.2};entryY={ry:.2};"));
                            }
                            let tgt_pt = if target_id.is_none() { Some(wp) } else { None };
                            let eid = model.add_edge(
                                "",
                                &style,
                                Some(source_id.clone()),
                                target_id.clone(),
                                None,
                                tgt_pt,
                            );
                            selection.clear();
                            selection.push(eid);
                            events.changed = true;
                        }
                    }
                    keep = false;
                }
            }
            DragAction::EdgeEndpoint {
                edge_id,
                is_source,
                current_world,
                pushed_undo,
            } => {
                if primary_down
                    && let Some(wp) = world_pos
                {
                    if !*pushed_undo {
                        push_undo();
                        *pushed_undo = true;
                    }
                    *current_world = wp;
                    let snap_v = model
                        .cells
                        .iter()
                        .rev()
                        .find(|c| {
                            c.kind == CellKind::Vertex
                                && c.visible
                                && cell_abs_rect(model, &c.id)
                                    .is_some_and(|r| r.expand(10.0).contains(wp))
                        })
                        .map(|c| c.id.clone());
                    if let Some(ec) = model.cell_mut(edge_id) {
                        if *is_source {
                            ec.source = snap_v;
                            ec.style.remove("exitX");
                            ec.style.remove("exitY");
                            ec.geometry.source_point = if ec.source.is_none() { Some(wp) } else { None };
                        } else {
                            ec.target = snap_v;
                            ec.style.remove("entryX");
                            ec.style.remove("entryY");
                            ec.geometry.target_point = if ec.target.is_none() { Some(wp) } else { None };
                        }
                    }
                    events.changed = true;
                } else {
                    keep = false;
                }
            }
            DragAction::Waypoint {
                edge_id,
                index,
                pushed_undo,
            } => {
                if primary_down
                    && let Some(wp) = world_pos
                {
                    if !*pushed_undo {
                        push_undo();
                        *pushed_undo = true;
                    }
                    let snap = if model.grid && !shift_down { model.grid_size } else { 1.0 };
                    let p = Point::new((wp.x / snap).round() * snap, (wp.y / snap).round() * snap);
                    if let Some(ec) = model.cell_mut(edge_id)
                        && let Some(slot) = ec.geometry.points.get_mut(*index)
                    {
                        *slot = p;
                    }
                    events.changed = true;
                } else {
                    keep = false;
                }
            }
        }
        if keep {
            canvas.drag = Some(drag);
        }
    }
}

fn draw_grid(
    painter: &Painter,
    canvas_rect: Rect,
    canvas: &CanvasState,
    grid_size: f32,
    palette: &UiPalette,
) {
    let gs = grid_size.max(4.0);
    let step_px = gs * canvas.zoom;
    let minor_ok = step_px >= 6.0;
    let major = gs * 4.0;
    let major_px = major * canvas.zoom;
    if major_px < 10.0 {
        return;
    }

    let tl = canvas.screen_to_world(canvas_rect, canvas_rect.min);
    let br = canvas.screen_to_world(canvas_rect, canvas_rect.max);

    if minor_ok {
        let sx0 = (tl.x / gs).floor() as i32;
        let sx1 = (br.x / gs).ceil() as i32;
        let sy0 = (tl.y / gs).floor() as i32;
        let sy1 = (br.y / gs).ceil() as i32;
        let st = Stroke::new(1.0, palette.grid_minor);
        for ix in sx0..=sx1 {
            if ix % 4 == 0 {
                continue;
            }
            let x = canvas.world_to_screen(canvas_rect, Point::new(ix as f32 * gs, 0.0)).x;
            painter.line_segment([Pos2::new(x, canvas_rect.top()), Pos2::new(x, canvas_rect.bottom())], st);
        }
        for iy in sy0..=sy1 {
            if iy % 4 == 0 {
                continue;
            }
            let y = canvas.world_to_screen(canvas_rect, Point::new(0.0, iy as f32 * gs)).y;
            painter.line_segment([Pos2::new(canvas_rect.left(), y), Pos2::new(canvas_rect.right(), y)], st);
        }
    }

    let mx0 = (tl.x / major).floor() as i32;
    let mx1 = (br.x / major).ceil() as i32;
    let my0 = (tl.y / major).floor() as i32;
    let my1 = (br.y / major).ceil() as i32;
    let st_m = Stroke::new(1.0, palette.grid_major);
    for ix in mx0..=mx1 {
        let x = canvas.world_to_screen(canvas_rect, Point::new(ix as f32 * major, 0.0)).x;
        painter.line_segment([Pos2::new(x, canvas_rect.top()), Pos2::new(x, canvas_rect.bottom())], st_m);
    }
    for iy in my0..=my1 {
        let y = canvas.world_to_screen(canvas_rect, Point::new(0.0, iy as f32 * major)).y;
        painter.line_segment([Pos2::new(canvas_rect.left(), y), Pos2::new(canvas_rect.right(), y)], st_m);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_vertex(
    painter: &Painter,
    canvas_rect: Rect,
    canvas: &CanvasState,
    model: &GraphModel,
    cell: &Cell,
    abs_rect: DRect,
    palette: &UiPalette,
    hide_text: bool,
) {
    let st = &cell.style;
    let kind = st.shape_kind();
    let opacity = st.opacity();
    let scheme = palette.scheme;

    let fill = if kind == ShapeKind::Text || kind == ShapeKind::Line {
        Color32::TRANSPARENT
    } else {
        scheme
            .resolve_fill(st.get("fillColor"))
            .map(|c| to_color32(c.with_alpha_mul(opacity)))
            .unwrap_or(Color32::TRANSPARENT)
    };
    let stroke_c = if kind == ShapeKind::Text {
        Color32::TRANSPARENT
    } else {
        scheme
            .resolve_stroke(st.get("strokeColor"))
            .map(|c| to_color32(c.with_alpha_mul(opacity)))
            .unwrap_or(Color32::TRANSPARENT)
    };
    let sw = (st.stroke_width() * canvas.zoom).max(if stroke_c.a() > 0 { 0.8 } else { 0.0 });
    let stroke = Stroke::new(sw, stroke_c);

    let scr_rect = canvas.rect_to_screen(canvas_rect, abs_rect);
    let core_rect = DRect::new(scr_rect.left(), scr_rect.top(), scr_rect.width(), scr_rect.height());

    let rot = st.rotation_deg();
    let shadow = (st.shadow() || model.shadow) && kind != ShapeKind::Text;

    draw_shape_geometry(
        painter,
        kind,
        core_rect,
        fill,
        stroke,
        st.is_rounded(),
        st.arc_size_ratio(),
        st.swimlane_header_size() * canvas.zoom,
        st.dash_style(),
        scheme,
        shadow,
        st.glass(),
        rot,
    );

    // Optional gradient tint bar
    if let Some(grad_hex) = st.get("gradientColor")
        && let Some(gc) = scheme.resolve_optional(Some(grad_hex))
        && kind == ShapeKind::Rectangle
        && rot.abs() < 0.01
    {
        let top_c = fill;
        let bot_c = to_color32(gc.with_alpha_mul(opacity));
        let mut mesh = egui::Mesh::default();
        let tl = scr_rect.left_top();
        let tr = scr_rect.right_top();
        let br = scr_rect.right_bottom();
        let bl = scr_rect.left_bottom();
        mesh.colored_vertex(tl, top_c);
        mesh.colored_vertex(tr, top_c);
        mesh.colored_vertex(br, bot_c);
        mesh.colored_vertex(bl, bot_c);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));
        painter.rect_stroke(scr_rect, CornerRadius::ZERO, stroke, StrokeKind::Middle);
    }

    if hide_text {
        return;
    }

    let label = cell.plain_label();
    if label.trim().is_empty() {
        return;
    }

    let text_color = to_color32(scheme.resolve_font(st.get("fontColor")).with_alpha_mul(opacity));
    let font_size = (st.font_size(12.0) * canvas.zoom).clamp(5.0, 180.0);
    let bold_font = FontId::new(font_size, FontFamily::Name("Bold".into()));
    let body_family = if st.font_family().to_ascii_lowercase().contains("courier")
        || st.font_family().to_ascii_lowercase().contains("mono")
    {
        FontFamily::Monospace
    } else {
        FontFamily::Proportional
    };
    let font_id = if st.is_bold() {
        bold_font.clone()
    } else {
        FontId::new(font_size, body_family.clone())
    };

    // Swimlane with multi-line label (UML class / ER table): header line centered, body lines below
    if kind == ShapeKind::Swimlane && label.contains('\n') {
        let mut lines = label.lines();
        let header_line = lines.next().unwrap_or("");
        let hh = (st.swimlane_header_size() * canvas.zoom).min(scr_rect.height() * 0.6);
        let hr = Rect::from_min_size(scr_rect.min, Vec2::new(scr_rect.width(), hh));
        painter.text(hr.center(), Align2::CENTER_CENTER, header_line, bold_font, text_color);

        let body_font = FontId::new((font_size * 0.92).max(5.0), body_family);
        let pad = (st.spacing() * canvas.zoom).max(4.0);
        let mut y = scr_rect.top() + hh + pad;
        let line_step = font_size * 1.28;
        let div_color = to_color32(
            scheme
                .resolve_stroke(st.get("strokeColor"))
                .unwrap_or_else(|| scheme.default_stroke())
                .with_alpha_mul(opacity * 0.6),
        );
        for line in lines {
            if line.trim() == "---" {
                painter.line_segment(
                    [Pos2::new(scr_rect.left(), y + 2.0), Pos2::new(scr_rect.right(), y + 2.0)],
                    Stroke::new(1.0, div_color),
                );
                y += 7.0 * canvas.zoom;
            } else {
                painter.text(
                    Pos2::new(scr_rect.left() + pad + 2.0, y),
                    Align2::LEFT_TOP,
                    line,
                    body_font.clone(),
                    text_color,
                );
                y += line_step;
            }
        }
        return;
    }

    let text_area = match kind {
        ShapeKind::Swimlane => {
            let hh = (st.swimlane_header_size() * canvas.zoom).min(scr_rect.height() * 0.6);
            Rect::from_min_size(scr_rect.min, Vec2::new(scr_rect.width(), hh))
        }
        ShapeKind::Actor => Rect::from_min_size(
            Pos2::new(scr_rect.left() - 36.0 * canvas.zoom, scr_rect.bottom() + 2.0),
            Vec2::new(scr_rect.width() + 72.0 * canvas.zoom, 30.0 * canvas.zoom),
        ),
        ShapeKind::Callout => Rect::from_min_size(
            scr_rect.min,
            Vec2::new(scr_rect.width(), scr_rect.height() * 0.72),
        ),
        _ => scr_rect,
    };

    let pad = (st.spacing() * canvas.zoom).min(text_area.width() * 0.2);
    let inner = text_area.shrink(pad);

    let h_align = st.h_align();
    let v_align = st.v_align();

    let galley = if st.word_wrap() && inner.width() > 20.0 {
        painter.layout(label.clone(), font_id.clone(), text_color, inner.width())
    } else {
        painter.layout_no_wrap(label.clone(), font_id.clone(), text_color)
    };

    let pos_x = match h_align {
        HAlign::Left => inner.left(),
        HAlign::Center => inner.center().x - galley.size().x * 0.5,
        HAlign::Right => inner.right() - galley.size().x,
    };
    let pos_y = match v_align {
        VAlign::Top => inner.top(),
        VAlign::Middle => inner.center().y - galley.size().y * 0.5,
        VAlign::Bottom => inner.bottom() - galley.size().y,
    };
    let pos = Pos2::new(pos_x, pos_y);
    let g_size = galley.size();

    // Label background if specified
    if let Some(lbg) = scheme.resolve_optional(st.get("labelBackgroundColor")) {
        let lr = Rect::from_min_size(pos, g_size).expand(2.0);
        painter.rect_filled(lr, CornerRadius::same(2), to_color32(lbg));
    }

    painter.galley(pos, galley, text_color);

    if st.is_underline() {
        let uy = pos.y + g_size.y - 1.0;
        painter.line_segment([Pos2::new(pos.x, uy), Pos2::new(pos.x + g_size.x, uy)], Stroke::new(1.0, text_color));
    }
    if st.is_strikethrough() {
        let sy = pos.y + g_size.y * 0.52;
        painter.line_segment([Pos2::new(pos.x, sy), Pos2::new(pos.x + g_size.x, sy)], Stroke::new(1.0, text_color));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_shape_geometry(
    painter: &Painter,
    kind: ShapeKind,
    r: DRect,
    fill: Color32,
    stroke: Stroke,
    rounded: bool,
    arc_ratio: f32,
    swimlane_header: f32,
    dash: DashStyle,
    scheme: ColorScheme,
    shadow: bool,
    glass: bool,
    rotation_deg: f32,
) {
    let center = r.center();
    let xf = |p: Point| -> Pos2 {
        let rp = rotate_point(p, center, rotation_deg);
        Pos2::new(rp.x, rp.y)
    };
    let er = Rect::from_min_max(Pos2::new(r.left(), r.top()), Pos2::new(r.right(), r.bottom()));
    let shadow_c = if scheme.is_dark() {
        Color32::from_rgba_unmultiplied(0, 0, 0, 100)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 42)
    };

    match kind {
        ShapeKind::Text => {}
        ShapeKind::Line => {
            let a = xf(Point::new(r.left(), r.center().y));
            let b = xf(Point::new(r.right(), r.center().y));
            stroke_polyline(painter, &[a, b], stroke, dash);
        }
        ShapeKind::Rectangle | ShapeKind::Terminator | ShapeKind::Delay => {
            let rad = match kind {
                ShapeKind::Terminator => r.h * 0.5,
                ShapeKind::Delay => r.h * 0.4,
                _ if rounded => r.w.min(r.h) * arc_ratio,
                _ => 0.0,
            };
            if rotation_deg.abs() < 0.01 {
                let cr = CornerRadius::same(rad.clamp(0.0, 250.0).round() as u8);
                if shadow && fill.a() > 0 {
                    painter.rect_filled(er.translate(Vec2::new(3.0, 4.0)), cr, shadow_c);
                }
                painter.rect_filled(er, cr, fill);
                if glass && fill.a() > 0 {
                    let top_half = Rect::from_min_size(er.min, Vec2::new(er.width(), er.height() * 0.45));
                    painter.rect_filled(top_half, cr, Color32::from_rgba_unmultiplied(255, 255, 255, 55));
                }
                if stroke.width > 0.0 && stroke.color.a() > 0 {
                    if dash == DashStyle::Solid {
                        painter.rect_stroke(er, cr, stroke, StrokeKind::Middle);
                    } else {
                        let pts = vec![er.left_top(), er.right_top(), er.right_bottom(), er.left_bottom(), er.left_top()];
                        stroke_polyline(painter, &pts, stroke, dash);
                    }
                }
            } else {
                let pts = vec![
                    xf(Point::new(r.left(), r.top())),
                    xf(Point::new(r.right(), r.top())),
                    xf(Point::new(r.right(), r.bottom())),
                    xf(Point::new(r.left(), r.bottom())),
                ];
                if shadow && fill.a() > 0 {
                    let sp: Vec<Pos2> = pts.iter().map(|p| *p + Vec2::new(3.0, 4.0)).collect();
                    painter.add(PathShape::convex_polygon(sp, shadow_c, Stroke::NONE));
                }
                painter.add(PathShape::convex_polygon(pts, fill, stroke));
            }
        }
        ShapeKind::Ellipse | ShapeKind::OrGate | ShapeKind::SumGate => {
            let segs = 40usize;
            let pts: Vec<Pos2> = (0..segs)
                .map(|i| {
                    let a = i as f32 / segs as f32 * 2.0 * PI;
                    xf(Point::new(
                        center.x + a.cos() * r.w * 0.5,
                        center.y + a.sin() * r.h * 0.5,
                    ))
                })
                .collect();
            if shadow && fill.a() > 0 {
                let sp: Vec<Pos2> = pts.iter().map(|p| *p + Vec2::new(3.0, 4.0)).collect();
                painter.add(PathShape::convex_polygon(sp, shadow_c, Stroke::NONE));
            }
            painter.add(PathShape::convex_polygon(
                pts.clone(),
                fill,
                if dash == DashStyle::Solid { stroke } else { Stroke::NONE },
            ));
            if dash != DashStyle::Solid && stroke.width > 0.0 {
                let mut closed = pts;
                closed.push(closed[0]);
                stroke_polyline(painter, &closed, stroke, dash);
            }
            if kind == ShapeKind::OrGate {
                painter.line_segment([xf(Point::new(r.left(), center.y)), xf(Point::new(r.right(), center.y))], stroke);
                painter.line_segment([xf(Point::new(center.x, r.top())), xf(Point::new(center.x, r.bottom()))], stroke);
            } else if kind == ShapeKind::SumGate {
                let rx = r.w * 0.35;
                let ry = r.h * 0.35;
                painter.line_segment(
                    [xf(Point::new(center.x - rx, center.y - ry)), xf(Point::new(center.x + rx, center.y + ry))],
                    stroke,
                );
                painter.line_segment(
                    [xf(Point::new(center.x + rx, center.y - ry)), xf(Point::new(center.x - rx, center.y + ry))],
                    stroke,
                );
            }
        }
        ShapeKind::Cylinder => {
            let ry = (r.h * 0.14).min(18.0);
            let rx = r.w * 0.5;
            let mut body = Vec::new();
            for i in 0..=16 {
                let a = PI + i as f32 / 16.0 * PI;
                body.push(xf(Point::new(center.x + a.cos() * rx, r.top() + ry + a.sin() * ry)));
            }
            for i in 0..=16 {
                let a = i as f32 / 16.0 * PI;
                body.push(xf(Point::new(center.x + a.cos() * rx, r.bottom() - ry + a.sin() * ry)));
            }
            if shadow && fill.a() > 0 {
                let sp: Vec<Pos2> = body.iter().map(|p| *p + Vec2::new(3.0, 4.0)).collect();
                painter.add(PathShape::convex_polygon(sp, shadow_c, Stroke::NONE));
            }
            painter.add(PathShape::convex_polygon(body, fill, stroke));
            let rim: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = i as f32 / 16.0 * PI;
                    xf(Point::new(center.x + a.cos() * rx, r.top() + ry + a.sin() * ry))
                })
                .collect();
            painter.add(PathShape::line(rim, stroke));
        }
        ShapeKind::Swimlane => {
            let hh = swimlane_header.min(r.h * 0.6).max(12.0);
            let body_bg = to_color32(scheme.default_paper_bg().with_alpha_mul(0.85));
            if shadow {
                painter.rect_filled(er.translate(Vec2::new(3.0, 4.0)), CornerRadius::ZERO, shadow_c);
            }
            painter.rect(er, CornerRadius::ZERO, body_bg, stroke, StrokeKind::Middle);
            let hr = Rect::from_min_size(er.min, Vec2::new(er.width(), hh));
            painter.rect(hr, CornerRadius::ZERO, fill, stroke, StrokeKind::Middle);
        }
        ShapeKind::Process => {
            let inset = (r.w * 0.1).clamp(6.0, 20.0);
            if shadow && fill.a() > 0 {
                painter.rect_filled(er.translate(Vec2::new(3.0, 4.0)), CornerRadius::ZERO, shadow_c);
            }
            painter.rect(er, CornerRadius::ZERO, fill, stroke, StrokeKind::Middle);
            painter.line_segment([xf(Point::new(r.left() + inset, r.top())), xf(Point::new(r.left() + inset, r.bottom()))], stroke);
            painter.line_segment([xf(Point::new(r.right() - inset, r.top())), xf(Point::new(r.right() - inset, r.bottom()))], stroke);
        }
        ShapeKind::InternalStorage => {
            let dx = (r.w * 0.2).clamp(8.0, 24.0);
            let dy = (r.h * 0.2).clamp(8.0, 24.0);
            painter.rect(er, CornerRadius::ZERO, fill, stroke, StrokeKind::Middle);
            painter.line_segment([xf(Point::new(r.left() + dx, r.top())), xf(Point::new(r.left() + dx, r.bottom()))], stroke);
            painter.line_segment([xf(Point::new(r.left(), r.top() + dy)), xf(Point::new(r.right(), r.top() + dy))], stroke);
        }
        ShapeKind::Actor => {
            let hr = (r.w * 0.24).min(r.h * 0.16);
            let head_cy = r.top() + hr + 1.0;
            let shoulder_y = head_cy + hr + r.h * 0.14;
            let hip_y = r.top() + r.h * 0.68;
            painter.circle(xf(Point::new(center.x, head_cy)), hr, fill, stroke);
            painter.line_segment([xf(Point::new(center.x, head_cy + hr)), xf(Point::new(center.x, hip_y))], stroke);
            painter.line_segment([xf(Point::new(r.left() + r.w * 0.1, shoulder_y)), xf(Point::new(r.right() - r.w * 0.1, shoulder_y))], stroke);
            painter.line_segment([xf(Point::new(center.x, hip_y)), xf(Point::new(r.left() + r.w * 0.12, r.bottom()))], stroke);
            painter.line_segment([xf(Point::new(center.x, hip_y)), xf(Point::new(r.right() - r.w * 0.12, r.bottom()))], stroke);
        }
        ShapeKind::Note => {
            let fold = (r.w.min(r.h) * 0.22).clamp(10.0, 26.0);
            let pts = vec![
                xf(Point::new(r.left(), r.top())),
                xf(Point::new(r.right() - fold, r.top())),
                xf(Point::new(r.right(), r.top() + fold)),
                xf(Point::new(r.right(), r.bottom())),
                xf(Point::new(r.left(), r.bottom())),
            ];
            if shadow && fill.a() > 0 {
                let sp: Vec<Pos2> = pts.iter().map(|p| *p + Vec2::new(3.0, 4.0)).collect();
                painter.add(PathShape::convex_polygon(sp, shadow_c, Stroke::NONE));
            }
            painter.add(PathShape::convex_polygon(pts, fill, stroke));
            painter.add(PathShape::line(
                vec![
                    xf(Point::new(r.right() - fold, r.top())),
                    xf(Point::new(r.right() - fold, r.top() + fold)),
                    xf(Point::new(r.right(), r.top() + fold)),
                ],
                stroke,
            ));
        }
        ShapeKind::Cube => {
            let d = (r.w.min(r.h) * 0.22).clamp(10.0, 26.0);
            let pts = vec![
                xf(Point::new(r.left(), r.top() + d)),
                xf(Point::new(r.left() + d, r.top())),
                xf(Point::new(r.right(), r.top())),
                xf(Point::new(r.right(), r.bottom() - d)),
                xf(Point::new(r.right() - d, r.bottom())),
                xf(Point::new(r.left(), r.bottom())),
            ];
            if shadow && fill.a() > 0 {
                let sp: Vec<Pos2> = pts.iter().map(|p| *p + Vec2::new(3.0, 4.0)).collect();
                painter.add(PathShape::convex_polygon(sp, shadow_c, Stroke::NONE));
            }
            painter.add(PathShape::convex_polygon(pts, fill, stroke));
            painter.add(PathShape::line(
                vec![
                    xf(Point::new(r.left(), r.top() + d)),
                    xf(Point::new(r.right() - d, r.top() + d)),
                    xf(Point::new(r.right(), r.top())),
                ],
                stroke,
            ));
            painter.line_segment(
                [xf(Point::new(r.right() - d, r.top() + d)), xf(Point::new(r.right() - d, r.bottom()))],
                stroke,
            );
        }
        ShapeKind::Document | ShapeKind::MultiDocument => {
            let draw_doc = |dx: f32, dy: f32| {
                let wave = r.h * 0.12;
                let mut pts = vec![
                    xf(Point::new(r.left() + dx, r.top() + dy)),
                    xf(Point::new(r.right() + dx, r.top() + dy)),
                    xf(Point::new(r.right() + dx, r.bottom() - wave + dy)),
                ];
                for i in 1..=16 {
                    let t = i as f32 / 16.0;
                    let x = r.right() - r.w * t + dx;
                    let y = r.bottom() - wave + (t * 2.0 * PI).sin() * wave * 0.9 + dy;
                    pts.push(xf(Point::new(x, y)));
                }
                draw_concave_polygon(painter, &pts, fill, stroke);
            };
            if kind == ShapeKind::MultiDocument {
                draw_doc(5.0, -5.0);
            }
            draw_doc(0.0, 0.0);
        }
        ShapeKind::Cloud => {
            let x = r.left();
            let y = r.top();
            let w = r.w;
            let h = r.h;
            let segs = [
                (0.25, 0.25, 0.05, 0.25, 0.00, 0.50, 0.16, 0.55),
                (0.16, 0.55, 0.00, 0.66, 0.18, 0.90, 0.34, 0.80),
                (0.34, 0.80, 0.45, 1.00, 0.70, 1.00, 0.80, 0.80),
                (0.80, 0.80, 1.00, 0.80, 1.00, 0.60, 0.875, 0.50),
                (0.875, 0.50, 1.00, 0.30, 0.80, 0.10, 0.625, 0.20),
                (0.625, 0.20, 0.50, 0.05, 0.30, 0.05, 0.25, 0.25),
            ];
            let mut pts = Vec::new();
            for (x0, y0, x1, y1, x2, y2, x3, y3) in segs {
                let p0 = Pos2::new(x + w * x0, y + h * y0);
                let p1 = Pos2::new(x + w * x1, y + h * y1);
                let p2 = Pos2::new(x + w * x2, y + h * y2);
                let p3 = Pos2::new(x + w * x3, y + h * y3);
                let cb = CubicBezierShape::from_points_stroke([p0, p1, p2, p3], false, Color32::TRANSPARENT, stroke);
                pts.extend(cb.flatten(Some(0.6)));
            }
            if shadow && fill.a() > 0 {
                let sp: Vec<Pos2> = pts.iter().map(|p| *p + Vec2::new(3.0, 4.0)).collect();
                draw_concave_polygon(painter, &sp, shadow_c, Stroke::NONE);
            }
            draw_concave_polygon(painter, &pts, fill, stroke);
        }
        other => {
            let poly = drawio_core::export::shape_polygon_points(other, r);
            let pts: Vec<Pos2> = poly.into_iter().map(xf).collect();
            if shadow && fill.a() > 0 {
                let sp: Vec<Pos2> = pts.iter().map(|p| *p + Vec2::new(3.0, 4.0)).collect();
                painter.add(PathShape::convex_polygon(sp, shadow_c, Stroke::NONE));
            }
            let is_concave = matches!(
                other,
                ShapeKind::Callout | ShapeKind::Star | ShapeKind::Step | ShapeKind::BlockArrow | ShapeKind::Tape
            );
            if is_concave {
                // Draw fill via fan or simple convex poly (egui handles earcut via convex? Use closed mesh for non-convex!)
                draw_concave_polygon(painter, &pts, fill, stroke);
            } else {
                painter.add(PathShape::convex_polygon(pts, fill, stroke));
            }
        }
    }
}

fn draw_concave_polygon(painter: &Painter, pts: &[Pos2], fill: Color32, stroke: Stroke) {
    if pts.len() < 3 {
        return;
    }
    if fill.a() > 0 {
        // Simple ear-clipping triangulation for clean concave fills
        let mut idx: Vec<usize> = (0..pts.len()).collect();
        let mut mesh = egui::Mesh::default();
        for p in pts {
            mesh.colored_vertex(*p, fill);
        }
        let area = polygon_signed_area(pts);
        if area < 0.0 {
            idx.reverse();
        }
        let mut guard = 0;
        while idx.len() > 2 && guard < 200 {
            guard += 1;
            let mut clipped = false;
            let n = idx.len();
            for i in 0..n {
                let a = idx[(i + n - 1) % n];
                let b = idx[i];
                let c = idx[(i + 1) % n];
                let pa = pts[a];
                let pb = pts[b];
                let pc = pts[c];
                if cross2(pa, pb, pc) <= 0.0 {
                    continue;
                }
                let any_inside = idx.iter().any(|&k| {
                    k != a && k != b && k != c && point_in_triangle(pts[k], pa, pb, pc)
                });
                if !any_inside {
                    mesh.add_triangle(a as u32, b as u32, c as u32);
                    idx.remove(i);
                    clipped = true;
                    break;
                }
            }
            if !clipped {
                break;
            }
        }
        painter.add(egui::Shape::mesh(mesh));
    }
    if stroke.width > 0.0 && stroke.color.a() > 0 {
        painter.add(PathShape::closed_line(pts.to_vec(), stroke));
    }
}

fn cross2(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn polygon_signed_area(pts: &[Pos2]) -> f32 {
    let mut sum = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum * 0.5
}

fn point_in_triangle(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let c1 = cross2(a, b, p);
    let c2 = cross2(b, c, p);
    let c3 = cross2(c, a, p);
    c1 >= -0.01 && c2 >= -0.01 && c3 >= -0.01
}

fn stroke_polyline(painter: &Painter, pts: &[Pos2], stroke: Stroke, dash: DashStyle) {
    match dash {
        DashStyle::Solid => {
            painter.add(PathShape::line(pts.to_vec(), stroke));
        }
        DashStyle::Dashed => {
            let d = (stroke.width * 5.0).max(6.0);
            let g = (stroke.width * 3.0).max(4.0);
            draw_dashed_polyline(painter, pts, stroke, d, g);
        }
        DashStyle::Dotted => {
            let d = (stroke.width * 1.4).max(2.0);
            let g = (stroke.width * 3.0).max(4.0);
            draw_dashed_polyline(painter, pts, stroke, d, g);
        }
    }
}

pub fn draw_dashed_polyline(
    painter: &Painter,
    pts: &[Pos2],
    stroke: Stroke,
    dash_len: f32,
    gap_len: f32,
) {
    let cycle = (dash_len + gap_len).max(1.0);
    let mut acc = 0.0f32;
    for seg in pts.windows(2) {
        let a = seg[0];
        let b = seg[1];
        let len = a.distance(b);
        if len < 0.1 {
            continue;
        }
        let dir = (b - a) / len;
        let mut t = 0.0f32;
        while t < len {
            let phase = acc % cycle;
            if phase < dash_len {
                let take = (dash_len - phase).min(len - t);
                painter.line_segment([a + dir * t, a + dir * (t + take)], stroke);
                t += take;
                acc += take;
            } else {
                let skip = (cycle - phase).min(len - t);
                t += skip;
                acc += skip;
            }
        }
    }
}

fn draw_edge(
    painter: &Painter,
    canvas_rect: Rect,
    canvas: &CanvasState,
    model: &GraphModel,
    cell: &Cell,
    palette: &UiPalette,
) {
    let pts_w = drawio_core::route_edge(model, cell);
    if pts_w.len() < 2 {
        return;
    }
    let pts: Vec<Pos2> = pts_w
        .iter()
        .map(|p| canvas.world_to_screen(canvas_rect, *p))
        .collect();
    let st = &cell.style;
    let opacity = st.opacity();
    let stroke_c = palette
        .scheme
        .resolve_stroke(st.get("strokeColor"))
        .unwrap_or_else(|| palette.scheme.default_stroke())
        .with_alpha_mul(opacity);
    let c32 = to_color32(stroke_c);
    let sw = (st.stroke_width() * canvas.zoom).max(1.0);
    let stroke = Stroke::new(sw, c32);
    let paper_c = to_color32(palette.scheme.default_paper_bg());

    stroke_polyline(painter, &pts, stroke, st.dash_style());

    let n = pts.len();
    if st.end_arrow() != ArrowHead::None {
        draw_arrowhead(
            painter,
            pts[n - 2],
            pts[n - 1],
            st.end_arrow(),
            st.end_fill(),
            st.end_size() * canvas.zoom,
            c32,
            paper_c,
        );
    }
    if st.start_arrow() != ArrowHead::None {
        draw_arrowhead(
            painter,
            pts[1],
            pts[0],
            st.start_arrow(),
            st.start_fill(),
            st.start_size() * canvas.zoom,
            c32,
            paper_c,
        );
    }

    // Edge label badge
    let label = cell.plain_label();
    if !label.trim().is_empty() && canvas.editing_id.as_deref() != Some(cell.id.as_str()) {
        let mid_w = polyline_midpoint(&pts_w);
        let mid = canvas.world_to_screen(canvas_rect, mid_w);
        let fs = (st.font_size(11.0) * canvas.zoom).clamp(6.0, 96.0);
        let fc = to_color32(palette.scheme.resolve_font(st.get("fontColor")).with_alpha_mul(opacity));
        let bg = palette
            .scheme
            .resolve_optional(st.get("labelBackgroundColor"))
            .map(to_color32)
            .unwrap_or(paper_c);
        let galley = painter.layout_no_wrap(label, FontId::proportional(fs), fc);
        let lr = Rect::from_center_size(mid, galley.size() + Vec2::new(8.0, 4.0));
        painter.rect_filled(lr, CornerRadius::same(2), bg);
        painter.text(mid, Align2::CENTER_CENTER, galley.text(), FontId::proportional(fs), fc);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_arrowhead(
    painter: &Painter,
    from: Pos2,
    tip: Pos2,
    kind: ArrowHead,
    filled: bool,
    size: f32,
    color: Color32,
    bg: Color32,
) {
    let dir_v = tip - from;
    let len = dir_v.length();
    if len < 0.01 {
        return;
    }
    let u = dir_v / len;
    let perp = Vec2::new(-u.y, u.x);
    let s = size.max(4.5);
    let fill = if filled { color } else { bg };
    let st = Stroke::new(1.3, color);

    match kind {
        ArrowHead::None => {}
        ArrowHead::Classic | ArrowHead::Block => {
            let base = tip - u * s;
            let p1 = base + perp * (s * 0.45);
            let p2 = base - perp * (s * 0.45);
            painter.add(PathShape::convex_polygon(vec![tip, p1, p2], fill, st));
        }
        ArrowHead::Open => {
            let base = tip - u * s;
            painter.line_segment([base + perp * (s * 0.48), tip], st);
            painter.line_segment([base - perp * (s * 0.48), tip], st);
        }
        ArrowHead::Oval => {
            let c = tip - u * (s * 0.45);
            painter.circle(c, s * 0.42, fill, st);
        }
        ArrowHead::Diamond | ArrowHead::DiamondThin => {
            let w_fac = if kind == ArrowHead::DiamondThin { 0.34 } else { 0.48 };
            let mid = tip - u * (s * 0.72);
            let tail = tip - u * (s * 1.44);
            let pts = vec![tip, mid + perp * (s * w_fac), tail, mid - perp * (s * w_fac)];
            painter.add(PathShape::convex_polygon(pts, fill, st));
        }
    }
}

fn draw_selection_overlay(
    painter: &Painter,
    canvas_rect: Rect,
    canvas: &CanvasState,
    model: &GraphModel,
    selection: &[String],
    palette: &UiPalette,
) {
    let single = selection.len() == 1;
    let stroke = Stroke::new(1.3, palette.selection);
    for id in selection {
        let Some(cell) = model.cell(id) else {
            continue;
        };
        match cell.kind {
            CellKind::Vertex => {
                let Some(r) = cell_abs_rect(model, id) else {
                    continue;
                };
                let rot = cell.style.rotation_deg();
                let c = r.center();
                let corners = [
                    canvas.world_to_screen(canvas_rect, rotate_point(Point::new(r.left(), r.top()), c, rot)),
                    canvas.world_to_screen(canvas_rect, rotate_point(Point::new(r.right(), r.top()), c, rot)),
                    canvas.world_to_screen(canvas_rect, rotate_point(Point::new(r.right(), r.bottom()), c, rot)),
                    canvas.world_to_screen(canvas_rect, rotate_point(Point::new(r.left(), r.bottom()), c, rot)),
                ];
                painter.add(PathShape::closed_line(corners.to_vec(), stroke));

                if single && !cell.locked {
                    for h in ResizeHandle::ALL {
                        let hp = canvas.world_to_screen(canvas_rect, rotate_point(h.pos_on_rect(r), c, rot));
                        let hr = Rect::from_center_size(hp, Vec2::splat(7.0));
                        painter.rect(hr, CornerRadius::same(1), Color32::WHITE, stroke, StrokeKind::Middle);
                    }
                    // Rotation handle above top edge
                    let top_mid = canvas.world_to_screen(canvas_rect, rotate_point(Point::new(c.x, r.top()), c, rot));
                    let knob = canvas.world_to_screen(
                        canvas_rect,
                        rotate_point(Point::new(c.x, r.top() - 24.0 / canvas.zoom), c, rot),
                    );
                    painter.line_segment([top_mid, knob], stroke);
                    painter.circle(knob, 4.5, Color32::WHITE, stroke);
                }
            }
            CellKind::Edge => {
                let pts_w = drawio_core::route_edge(model, cell);
                if pts_w.len() >= 2 {
                    let pts: Vec<Pos2> = pts_w
                        .iter()
                        .map(|p| canvas.world_to_screen(canvas_rect, *p))
                        .collect();
                    painter.add(PathShape::line(pts, Stroke::new(2.0, palette.selection.gamma_multiply(0.55))));
                    if single {
                        let (s, e) = drawio_core::edge_endpoints(model, cell);
                        for ep in [s, e] {
                            let sp = canvas.world_to_screen(canvas_rect, ep);
                            painter.circle(sp, 5.0, palette.port_active, Stroke::new(1.5, Color32::WHITE));
                        }
                        for wp in &cell.geometry.points {
                            let sp = canvas.world_to_screen(canvas_rect, *wp);
                            painter.rect(
                                Rect::from_center_size(sp, Vec2::splat(7.0)),
                                CornerRadius::same(1),
                                Color32::WHITE,
                                stroke,
                                StrokeKind::Middle,
                            );
                        }
                        if cell.geometry.points.is_empty() {
                            let mid = canvas.world_to_screen(canvas_rect, polyline_midpoint(&pts_w));
                            painter.circle(mid, 4.0, Color32::WHITE, stroke);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let _ = dist_point_to_polyline;
}
