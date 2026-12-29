use std::path::{Path, PathBuf};

use drawio_core::{
    cell_abs_rect,
    codec::{decode_mxfile, encode_mxfile, encode_mxgraph_model},
    export::{export_png, export_svg},
    templates::build_template,
    ArrowHead, Cell, CellKind, CellStyle, ColorScheme, Document, EdgeStyle, GraphModel, History,
    Page, ShapeTemplate,
};
use egui::{CornerRadius, Frame, Key, Margin, Panel, Stroke};

use crate::{
    canvas::{show_canvas, CanvasState, ContextAction, ToolMode},
    dialogs::show_dialogs,
    theme::{apply_theme, configure_fonts, UiPalette},
    ui_panels::{show_format_panel, show_menubar, show_page_tabs, show_sidebar, show_toolbar},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatTab {
    Diagram,
    Style,
    Text,
    Arrange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingConfirm {
    NewBlank,
    OpenFile,
}

pub struct DiagramsApp {
    pub doc: Document,
    pub active_page: usize,
    pub current_path: Option<PathBuf>,
    pub dirty: bool,
    pub history: History,
    pub selection: Vec<String>,
    pub clipboard: Vec<Cell>,
    pub canvas: CanvasState,
    pub scheme: ColorScheme,
    pub show_sidebar: bool,
    pub show_format_panel: bool,
    pub sidebar_search: String,
    pub format_tab: FormatTab,
    pub request_fit: bool,

    // Dialog states
    pub show_templates_dialog: bool,
    pub show_xml_dialog: bool,
    pub xml_buffer: String,
    pub xml_error: Option<String>,
    pub rename_page_idx: Option<usize>,
    pub rename_page_buf: String,
    pub pending_confirm: Option<PendingConfirm>,
    pub show_shortcuts_dialog: bool,
    pub show_about_dialog: bool,
    pub toast: Option<(String, f64)>,
    pending_toast: Option<String>,
}

impl DiagramsApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        configure_fonts(&cc.egui_ctx);
        let scheme = ColorScheme::Light;
        apply_theme(&cc.egui_ctx, scheme);

        let mut app = Self {
            doc: build_template("Flowchart"),
            active_page: 0,
            current_path: None,
            dirty: false,
            history: History::default(),
            selection: Vec::new(),
            clipboard: Vec::new(),
            canvas: CanvasState::default(),
            scheme,
            show_sidebar: true,
            show_format_panel: true,
            sidebar_search: String::new(),
            format_tab: FormatTab::Diagram,
            request_fit: false,
            show_templates_dialog: false,
            show_xml_dialog: false,
            xml_buffer: String::new(),
            xml_error: None,
            rename_page_idx: None,
            rename_page_buf: String::new(),
            pending_confirm: None,
            show_shortcuts_dialog: false,
            show_about_dialog: false,
            toast: None,
            pending_toast: None,
        };

        if let Some(path) = initial_file {
            app.open_path(&path);
        }
        app
    }

    pub fn window_file_label(&self) -> String {
        self.current_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled Diagram.drawio".to_string())
    }

    pub fn active_model(&self) -> &GraphModel {
        let idx = self.active_page.min(self.doc.pages.len().saturating_sub(1));
        &self.doc.pages[idx].model
    }

    pub fn active_model_mut(&mut self) -> &mut GraphModel {
        let idx = self.active_page.min(self.doc.pages.len().saturating_sub(1));
        &mut self.doc.pages[idx].model
    }

    pub fn push_undo(&mut self) {
        let snap = self.doc.clone();
        self.history.push(snap);
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.history.undo(self.doc.clone()) {
            self.doc = prev;
            self.active_page = self.active_page.min(self.doc.pages.len().saturating_sub(1));
            let model = &self.doc.pages[self.active_page].model;
            self.selection.retain(|id| model.cell(id).is_some());
            self.dirty = true;
            self.toast("Undo");
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.history.redo(self.doc.clone()) {
            self.doc = next;
            self.active_page = self.active_page.min(self.doc.pages.len().saturating_sub(1));
            let model = &self.doc.pages[self.active_page].model;
            self.selection.retain(|id| model.cell(id).is_some());
            self.dirty = true;
            self.toast("Redo");
        }
    }

    pub fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.scheme = if self.scheme.is_dark() {
            ColorScheme::Light
        } else {
            ColorScheme::Dark
        };
        apply_theme(ctx, self.scheme);
    }

    pub fn toast(&mut self, msg: &str) {
        self.pending_toast = Some(msg.to_string());
    }

    pub fn load_document(&mut self, doc: Document, path: Option<PathBuf>) {
        self.doc = doc;
        self.active_page = 0;
        self.current_path = path;
        self.dirty = false;
        self.selection.clear();
        self.history.clear();
        self.canvas.cancel_editing();
        self.request_fit = true;
    }

    pub fn request_guarded(&mut self, action: PendingConfirm) {
        if self.dirty {
            self.pending_confirm = Some(action);
        } else {
            self.execute_pending(action);
        }
    }

    pub fn execute_pending(&mut self, action: PendingConfirm) {
        match action {
            PendingConfirm::NewBlank => {
                self.load_document(Document::new_blank(), None);
                self.toast("New blank diagram");
            }
            PendingConfirm::OpenFile => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Diagram files", &["drawio", "xml"])
                    .pick_file()
                {
                    self.open_path(&path);
                }
            }
        }
    }

    pub fn open_path(&mut self, path: &Path) {
        match std::fs::read_to_string(path) {
            Ok(xml) => match decode_mxfile(&xml) {
                Ok(doc) => {
                    self.load_document(doc, Some(path.to_path_buf()));
                    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    self.toast(&format!("Opened {name}"));
                }
                Err(e) => self.toast(&format!("Failed to parse XML: {e}")),
            },
            Err(e) => self.toast(&format!("Failed to read file: {e}")),
        }
    }

    pub fn save_file(&mut self, save_as: bool) {
        let target = if save_as || self.current_path.is_none() {
            rfd::FileDialog::new()
                .set_file_name(self.window_file_label())
                .add_filter("draw.io Diagram", &["drawio", "xml"])
                .save_file()
        } else {
            self.current_path.clone()
        };
        let Some(path) = target else {
            return;
        };
        match encode_mxfile(&self.doc, self.doc.compressed) {
            Ok(xml) => match std::fs::write(&path, xml) {
                Ok(()) => {
                    self.current_path = Some(path.clone());
                    self.dirty = false;
                    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    self.toast(&format!("Saved {name}"));
                }
                Err(e) => self.toast(&format!("Save failed: {e}")),
            },
            Err(e) => self.toast(&format!("Encode failed: {e}")),
        }
    }

    pub fn export_svg_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("diagram.svg")
            .add_filter("SVG Vector Image", &["svg"])
            .save_file()
        else {
            return;
        };
        let svg = export_svg(self.active_model(), self.scheme, 24.0);
        match std::fs::write(&path, svg) {
            Ok(()) => self.toast("Exported SVG"),
            Err(e) => self.toast(&format!("SVG export failed: {e}")),
        }
    }

    pub fn export_png_dialog(&mut self, scale: f32) {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("diagram.png")
            .add_filter("PNG Image", &["png"])
            .save_file()
        else {
            return;
        };
        match export_png(self.active_model(), self.scheme, scale, 24.0) {
            Ok(bytes) => match std::fs::write(&path, bytes) {
                Ok(()) => self.toast("Exported PNG"),
                Err(e) => self.toast(&format!("PNG write failed: {e}")),
            },
            Err(e) => self.toast(&format!("PNG export failed: {e}")),
        }
    }

    pub fn open_xml_dialog(&mut self) {
        self.xml_buffer = encode_mxgraph_model(self.active_model());
        self.xml_error = None;
        self.show_xml_dialog = true;
    }

    pub fn insert_shape_at_center(&mut self, tpl: &ShapeTemplate) {
        self.push_undo();
        let center_w = drawio_core::Point::new(
            (self.active_model().page_width * 0.5) - tpl.width * 0.5 + (self.selection.len() as f32 * 16.0),
            (self.active_model().page_height * 0.35) - tpl.height * 0.5 + (self.selection.len() as f32 * 16.0),
        );
        let gs = if self.active_model().grid { self.active_model().grid_size } else { 1.0 };
        let x = (center_w.x / gs).round() * gs;
        let y = (center_w.y / gs).round() * gs;
        let id = if tpl.is_edge {
            let p1 = drawio_core::Point::new(x, y + tpl.height * 0.5);
            let p2 = drawio_core::Point::new(x + tpl.width, y + tpl.height * 0.5);
            self.active_model_mut().add_edge(tpl.default_value, tpl.style, None, None, Some(p1), Some(p2))
        } else {
            self.active_model_mut().add_vertex(tpl.default_value, tpl.style, x, y, tpl.width, tpl.height)
        };
        self.selection.clear();
        self.selection.push(id);
        self.dirty = true;
    }

    pub fn delete_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo();
        let ids = self.selection.clone();
        self.active_model_mut().remove_cells(&ids);
        self.selection.clear();
        self.dirty = true;
    }

    pub fn copy_selection(&mut self) {
        let m = self.active_model();
        self.clipboard = self
            .selection
            .iter()
            .filter_map(|id| m.cell(id).cloned())
            .collect();
        if !self.clipboard.is_empty() {
            self.toast(&format!("Copied {} item(s)", self.clipboard.len()));
        }
    }

    pub fn cut_selection(&mut self) {
        self.copy_selection();
        self.delete_selection();
    }

    pub fn paste_clipboard(&mut self) {
        if self.clipboard.is_empty() {
            return;
        }
        self.push_undo();
        let clips = self.clipboard.clone();
        let mut id_map = std::collections::HashMap::new();
        let mut new_sel = Vec::new();
        let m = self.active_model_mut();

        for c in &clips {
            if c.kind == CellKind::Vertex {
                let mut cloned = c.clone();
                let nid = m.alloc_id();
                id_map.insert(c.id.clone(), nid.clone());
                cloned.id = nid.clone();
                cloned.geometry.x += 20.0;
                cloned.geometry.y += 20.0;
                m.cells.push(cloned);
                new_sel.push(nid);
            }
        }
        for c in &clips {
            if c.kind == CellKind::Edge {
                let mut cloned = c.clone();
                let nid = m.alloc_id();
                cloned.id = nid.clone();
                cloned.source = cloned.source.and_then(|s| id_map.get(&s).cloned());
                cloned.target = cloned.target.and_then(|t| id_map.get(&t).cloned());
                if let Some(sp) = &mut cloned.geometry.source_point {
                    sp.x += 20.0;
                    sp.y += 20.0;
                }
                if let Some(tp) = &mut cloned.geometry.target_point {
                    tp.x += 20.0;
                    tp.y += 20.0;
                }
                for wp in &mut cloned.geometry.points {
                    wp.x += 20.0;
                    wp.y += 20.0;
                }
                m.cells.push(cloned);
                new_sel.push(nid);
            }
        }
        self.selection = new_sel;
        self.dirty = true;
    }

    pub fn duplicate_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.copy_selection();
        self.paste_clipboard();
    }

    pub fn select_all(&mut self) {
        self.selection = self
            .active_model()
            .cells
            .iter()
            .filter(|c| c.is_drawable() && c.visible)
            .map(|c| c.id.clone())
            .collect();
    }

    pub fn select_by_kind(&mut self, kind: CellKind) {
        self.selection = self
            .active_model()
            .cells
            .iter()
            .filter(|c| c.kind == kind && c.visible)
            .map(|c| c.id.clone())
            .collect();
    }

    pub fn apply_style_change(&mut self, mut f: impl FnMut(&mut CellStyle)) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo();
        let sel = self.selection.clone();
        let m = self.active_model_mut();
        for id in &sel {
            if let Some(c) = m.cell_mut(id) {
                f(&mut c.style);
            }
        }
        self.dirty = true;
    }

    pub fn toggle_style_bool(&mut self, key: &str) {
        let cur = self
            .selection
            .first()
            .and_then(|id| self.active_model().cell(id))
            .is_some_and(|c| c.style.get_bool(key, false));
        let next = if cur { "0" } else { "1" };
        self.apply_style_change(|s| s.set(key, next));
    }

    pub fn apply_edge_style_to_selection(&mut self, es: EdgeStyle) {
        let has_edge = self
            .selection
            .iter()
            .any(|id| self.active_model().cell(id).is_some_and(|c| c.kind == CellKind::Edge));
        if has_edge {
            self.push_undo();
            let sel = self.selection.clone();
            let m = self.active_model_mut();
            for id in &sel {
                if let Some(c) = m.cell_mut(id)
                    && c.kind == CellKind::Edge
                {
                    c.style.set_edge_style(es);
                }
            }
            self.dirty = true;
        }
    }

    pub fn apply_end_arrow_to_selection(&mut self, ah: ArrowHead) {
        let has_edge = self
            .selection
            .iter()
            .any(|id| self.active_model().cell(id).is_some_and(|c| c.kind == CellKind::Edge));
        if has_edge {
            self.push_undo();
            let sel = self.selection.clone();
            let m = self.active_model_mut();
            for id in &sel {
                if let Some(c) = m.cell_mut(id)
                    && c.kind == CellKind::Edge
                {
                    c.style.set("endArrow", ah.as_str());
                }
            }
            self.dirty = true;
        }
    }

    pub fn clear_edge_waypoints(&mut self) {
        self.push_undo();
        let sel = self.selection.clone();
        let m = self.active_model_mut();
        for id in &sel {
            if let Some(c) = m.cell_mut(id)
                && c.kind == CellKind::Edge
            {
                c.geometry.points.clear();
            }
        }
        self.dirty = true;
    }

    pub fn rotate_selection(&mut self, delta: f32) {
        self.push_undo();
        let sel = self.selection.clone();
        let m = self.active_model_mut();
        for id in &sel {
            if let Some(c) = m.cell_mut(id)
                && c.kind == CellKind::Vertex
            {
                let next = (c.style.rotation_deg() + delta).rem_euclid(360.0);
                c.style.set("rotation", format!("{next:.0}"));
            }
        }
        self.dirty = true;
    }

    pub fn align_selection(&mut self, mode: &str) {
        let rects: Vec<(String, drawio_core::Rect)> = self
            .selection
            .iter()
            .filter_map(|id| cell_abs_rect(self.active_model(), id).map(|r| (id.clone(), r)))
            .collect();
        if rects.len() < 2 {
            return;
        }
        self.push_undo();
        let min_x = rects.iter().map(|(_, r)| r.left()).fold(f32::INFINITY, f32::min);
        let max_x = rects.iter().map(|(_, r)| r.right()).fold(f32::NEG_INFINITY, f32::max);
        let min_y = rects.iter().map(|(_, r)| r.top()).fold(f32::INFINITY, f32::min);
        let max_y = rects.iter().map(|(_, r)| r.bottom()).fold(f32::NEG_INFINITY, f32::max);
        let mid_x = (min_x + max_x) * 0.5;
        let mid_y = (min_y + max_y) * 0.5;

        let m = self.active_model_mut();
        for (id, r) in rects {
            if let Some(c) = m.cell_mut(&id) {
                match mode {
                    "left" => c.geometry.x = min_x,
                    "center" => c.geometry.x = mid_x - r.w * 0.5,
                    "right" => c.geometry.x = max_x - r.w,
                    "top" => c.geometry.y = min_y,
                    "middle" => c.geometry.y = mid_y - r.h * 0.5,
                    "bottom" => c.geometry.y = max_y - r.h,
                    _ => {}
                }
            }
        }
        self.dirty = true;
    }

    pub fn distribute_selection(&mut self, horizontal: bool) {
        let mut rects: Vec<(String, drawio_core::Rect)> = self
            .selection
            .iter()
            .filter_map(|id| cell_abs_rect(self.active_model(), id).map(|r| (id.clone(), r)))
            .collect();
        if rects.len() < 3 {
            return;
        }
        self.push_undo();
        if horizontal {
            rects.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
            let first = rects.first().unwrap().1.left();
            let last_r = rects.last().unwrap().1.right();
            let total_w: f32 = rects.iter().map(|(_, r)| r.w).sum();
            let gap = ((last_r - first) - total_w) / (rects.len() - 1) as f32;
            let mut cur = first;
            let m = self.active_model_mut();
            for (id, r) in rects {
                if let Some(c) = m.cell_mut(&id) {
                    c.geometry.x = cur;
                }
                cur += r.w + gap;
            }
        } else {
            rects.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
            let first = rects.first().unwrap().1.top();
            let last_b = rects.last().unwrap().1.bottom();
            let total_h: f32 = rects.iter().map(|(_, r)| r.h).sum();
            let gap = ((last_b - first) - total_h) / (rects.len() - 1) as f32;
            let mut cur = first;
            let m = self.active_model_mut();
            for (id, r) in rects {
                if let Some(c) = m.cell_mut(&id) {
                    c.geometry.y = cur;
                }
                cur += r.h + gap;
            }
        }
        self.dirty = true;
    }

    pub fn add_page(&mut self) {
        self.push_undo();
        let n = self.doc.pages.len() + 1;
        let idx = self.doc.add_page(format!("Page-{n}"));
        self.active_page = idx;
        self.selection.clear();
        self.dirty = true;
    }

    pub fn switch_page(&mut self, idx: usize) {
        if idx < self.doc.pages.len() && idx != self.active_page {
            self.canvas.cancel_editing();
            self.active_page = idx;
            self.selection.clear();
        }
    }

    pub fn duplicate_page(&mut self, idx: usize) {
        if idx >= self.doc.pages.len() {
            return;
        }
        self.push_undo();
        let src = self.doc.pages[idx].clone();
        let new_id = self.doc.next_unique_page_id();
        let new_page = Page {
            id: new_id,
            name: format!("{} Copy", src.name),
            model: src.model,
        };
        self.doc.pages.insert(idx + 1, new_page);
        self.active_page = idx + 1;
        self.selection.clear();
        self.dirty = true;
    }

    pub fn delete_page(&mut self, idx: usize) {
        if self.doc.pages.len() <= 1 || idx >= self.doc.pages.len() {
            return;
        }
        self.push_undo();
        self.doc.pages.remove(idx);
        self.active_page = self.active_page.min(self.doc.pages.len() - 1);
        self.selection.clear();
        self.dirty = true;
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.canvas.editing_id.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }

        let (
            ctrl_n, ctrl_o, ctrl_s, ctrl_shift_s, ctrl_z, ctrl_y, ctrl_c, ctrl_x, ctrl_v, ctrl_d,
            ctrl_a, ctrl_plus, ctrl_minus, ctrl_0, del, f2, esc, key_v, key_h, key_g,
            arrow_l, arrow_r, arrow_u, arrow_d, shift,
        ) = ctx.input(|i| {
            let cmd = i.modifiers.command || i.modifiers.ctrl;
            let sh = i.modifiers.shift;
            (
                cmd && i.key_pressed(Key::N),
                cmd && i.key_pressed(Key::O),
                cmd && !sh && i.key_pressed(Key::S),
                cmd && sh && i.key_pressed(Key::S),
                cmd && !sh && i.key_pressed(Key::Z),
                cmd && (i.key_pressed(Key::Y) || (sh && i.key_pressed(Key::Z))),
                cmd && i.key_pressed(Key::C),
                cmd && i.key_pressed(Key::X),
                cmd && i.key_pressed(Key::V),
                cmd && i.key_pressed(Key::D),
                cmd && i.key_pressed(Key::A),
                cmd && (i.key_pressed(Key::Equals) || i.key_pressed(Key::Plus)),
                cmd && i.key_pressed(Key::Minus),
                cmd && i.key_pressed(Key::Num0),
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                i.key_pressed(Key::F2),
                i.key_pressed(Key::Escape),
                !cmd && i.key_pressed(Key::V),
                !cmd && i.key_pressed(Key::H),
                !cmd && i.key_pressed(Key::G),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                sh,
            )
        });

        if ctrl_n {
            self.request_guarded(PendingConfirm::NewBlank);
        } else if ctrl_o {
            self.request_guarded(PendingConfirm::OpenFile);
        } else if ctrl_shift_s {
            self.save_file(true);
        } else if ctrl_s {
            self.save_file(false);
        } else if ctrl_z {
            self.undo();
        } else if ctrl_y {
            self.redo();
        } else if ctrl_c {
            self.copy_selection();
        } else if ctrl_x {
            self.cut_selection();
        } else if ctrl_v {
            self.paste_clipboard();
        } else if ctrl_d {
            self.duplicate_selection();
        } else if ctrl_a {
            self.select_all();
        } else if ctrl_plus {
            self.canvas.zoom = (self.canvas.zoom * 1.2).clamp(0.15, 5.0);
        } else if ctrl_minus {
            self.canvas.zoom = (self.canvas.zoom / 1.2).clamp(0.15, 5.0);
        } else if ctrl_0 {
            self.canvas.zoom = 1.0;
        } else if del {
            self.delete_selection();
        } else if f2 {
            if let Some(id) = self.selection.first().cloned() {
                let idx = self.active_page.min(self.doc.pages.len().saturating_sub(1));
                self.canvas.start_editing(&self.doc.pages[idx].model, &id);
            }
        } else if esc {
            self.selection.clear();
            self.canvas.tool = ToolMode::Select;
        } else if key_v {
            self.canvas.tool = ToolMode::Select;
        } else if key_h {
            self.canvas.tool = ToolMode::Pan;
        } else if key_g {
            let m = self.active_model_mut();
            m.grid = !m.grid;
            self.dirty = true;
        }

        let step = if shift { 10.0 } else { 1.0 };
        let (dx, dy) = (
            (arrow_r as i32 - arrow_l as i32) as f32 * step,
            (arrow_d as i32 - arrow_u as i32) as f32 * step,
        );
        if (dx != 0.0 || dy != 0.0) && !self.selection.is_empty() {
            self.push_undo();
            let sel = self.selection.clone();
            let m = self.active_model_mut();
            for id in &sel {
                if let Some(c) = m.cell_mut(id)
                    && c.kind == CellKind::Vertex
                    && !c.locked
                {
                    c.geometry.x += dx;
                    c.geometry.y += dy;
                }
            }
            self.dirty = true;
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(first) = dropped.first() {
            self.open_path(first);
        }
    }

    fn handle_context_action(&mut self, action: ContextAction) {
        match action {
            ContextAction::EditText => {
                if let Some(id) = self.selection.first().cloned() {
                    let idx = self.active_page.min(self.doc.pages.len().saturating_sub(1));
                    self.canvas.start_editing(&self.doc.pages[idx].model, &id);
                }
            }
            ContextAction::Duplicate => self.duplicate_selection(),
            ContextAction::Cut => self.cut_selection(),
            ContextAction::Copy => self.copy_selection(),
            ContextAction::Paste => self.paste_clipboard(),
            ContextAction::Delete => self.delete_selection(),
            ContextAction::BringFront => {
                self.push_undo();
                let sel = self.selection.clone();
                self.active_model_mut().bring_to_front(&sel);
                self.dirty = true;
            }
            ContextAction::SendBack => {
                self.push_undo();
                let sel = self.selection.clone();
                self.active_model_mut().send_to_back(&sel);
                self.dirty = true;
            }
            ContextAction::BringForward => {
                self.push_undo();
                let sel = self.selection.clone();
                self.active_model_mut().bring_forward(&sel);
                self.dirty = true;
            }
            ContextAction::SendBackward => {
                self.push_undo();
                let sel = self.selection.clone();
                self.active_model_mut().send_backward(&sel);
                self.dirty = true;
            }
            ContextAction::SelectAll => self.select_all(),
            ContextAction::ClearWaypoints => self.clear_edge_waypoints(),
            ContextAction::ResetStyle => {
                self.apply_style_change(|s| {
                    let kind = s.shape_kind();
                    *s = CellStyle::default();
                    s.set_shape_kind(kind);
                    s.set("whiteSpace", "wrap");
                    s.set("html", "1");
                });
            }
            ContextAction::FitView => self.request_fit = true,
        }
    }
}

impl eframe::App for DiagramsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(msg) = self.pending_toast.take() {
            let now = ctx.input(|i| i.time);
            self.toast = Some((msg, now + 2.4));
        }

        // Update OS window title with active file name & dirty indicator
        let mark = if self.dirty { "* " } else { "" };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "{mark}{} — Diagrams RS",
            self.window_file_label()
        )));

        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);

        let palette = UiPalette::for_scheme(self.scheme);

        // Row 1: Header & Menubar (draw.io geMenubarContainer)
        Panel::top("menubar_panel")
            .exact_size(32.0)
            .show_separator_line(true)
            .frame(
                Frame::new()
                    .fill(palette.panel_bg)
                    .inner_margin(Margin::symmetric(10, 4))
                    .stroke(Stroke::new(0.5, palette.border)),
            )
            .show(ui, |ui| {
                show_menubar(ui, self, &palette);
            });

        // Row 2: Toolbar (draw.io geToolbarContainer)
        Panel::top("toolbar_panel")
            .exact_size(36.0)
            .show_separator_line(true)
            .frame(
                Frame::new()
                    .fill(palette.toolbar_bg)
                    .inner_margin(Margin::symmetric(8, 4))
                    .stroke(Stroke::new(0.5, palette.border)),
            )
            .show(ui, |ui| {
                show_toolbar(ui, self, &palette);
            });

        // Bottom Row: Page Tabs + Status Bar (draw.io geTabContainer)
        Panel::bottom("page_tabs_panel")
            .exact_size(32.0)
            .show_separator_line(true)
            .frame(
                Frame::new()
                    .fill(palette.panel_bg)
                    .inner_margin(Margin::symmetric(8, 3))
                    .stroke(Stroke::new(0.5, palette.border)),
            )
            .show(ui, |ui| {
                show_page_tabs(ui, self, &palette);
            });

        // Left Sidebar: Shapes Catalog (draw.io geSidebarContainer)
        if self.show_sidebar {
            Panel::left("sidebar_panel")
                .resizable(true)
                .default_size(226.0)
                .size_range(160.0..=360.0)
                .show_separator_line(true)
                .frame(
                    Frame::new()
                        .fill(palette.panel_bg)
                        .inner_margin(Margin::symmetric(8, 6))
                        .stroke(Stroke::new(0.5, palette.border)),
                )
                .show(ui, |ui| {
                    show_sidebar(ui, self, &palette);
                });
        }

        // Right Format Panel: Diagram / Style / Text / Arrange (draw.io geFormatContainer)
        if self.show_format_panel {
            Panel::right("format_panel")
                .resizable(true)
                .default_size(258.0)
                .size_range(210.0..=380.0)
                .show_separator_line(true)
                .frame(
                    Frame::new()
                        .fill(palette.panel_bg)
                        .inner_margin(Margin::symmetric(8, 4))
                        .stroke(Stroke::new(0.5, palette.border)),
                )
                .show(ui, |ui| {
                    show_format_panel(ui, self, &palette);
                });
        }

        // Center: Infinite Interactive Canvas (draw.io geDiagramContainer)
        egui::CentralPanel::default()
            .frame(Frame::new().fill(palette.workspace_bg).inner_margin(0.0).corner_radius(CornerRadius::ZERO))
            .show(ui, |ui| {
                let idx = self.active_page.min(self.doc.pages.len().saturating_sub(1));
                if self.request_fit {
                    self.request_fit = false;
                    let rect = ui.available_rect_before_wrap();
                    self.canvas.fit_to_model(rect, &self.doc.pages[idx].model);
                }

                let mut undo_snap: Option<Document> = None;
                let may_mutate = ctx.input(|i| {
                    i.pointer.any_pressed()
                        || i.pointer.any_down()
                        || i.pointer.any_released()
                        || i.key_pressed(Key::Enter)
                }) || self.canvas.editing_id.is_some();
                let pre_doc = may_mutate.then(|| self.doc.clone());
                let mut push_cb = || {
                    if undo_snap.is_none()
                        && let Some(ref d) = pre_doc
                    {
                        undo_snap = Some(d.clone());
                    }
                };
                let events = show_canvas(
                    ui,
                    &mut self.canvas,
                    &mut self.doc.pages[idx].model,
                    &mut self.selection,
                    &palette,
                    &mut push_cb,
                    !self.clipboard.is_empty(),
                );
                if let Some(snap) = undo_snap {
                    self.history.push(snap);
                }
                if events.changed {
                    self.dirty = true;
                }
                if let Some(act) = events.request_context_action {
                    self.handle_context_action(act);
                }
            });

        // Modals & Toasts
        show_dialogs(&ctx, self, &palette);
    }
}
