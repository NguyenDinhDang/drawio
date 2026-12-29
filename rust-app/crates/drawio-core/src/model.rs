use std::collections::BTreeMap;

/// 2D floating-point coordinate in diagram space.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn dist(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
        }
    }
}

/// Axis-aligned rectangle in diagram space.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn from_two_points(a: Point, b: Point) -> Self {
        let min_x = a.x.min(b.x);
        let min_y = a.y.min(b.y);
        let max_x = a.x.max(b.x);
        let max_y = a.y.max(b.y);
        Self {
            x: min_x,
            y: min_y,
            w: max_x - min_x,
            h: max_y - min_y,
        }
    }

    pub fn left(self) -> f32 {
        self.x
    }
    pub fn top(self) -> f32 {
        self.y
    }
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn center(self) -> Point {
        Point::new(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }

    pub fn intersects(self, other: Self) -> bool {
        self.left() <= other.right()
            && self.right() >= other.left()
            && self.top() <= other.bottom()
            && self.bottom() >= other.top()
    }

    pub fn expand(self, margin: f32) -> Self {
        Self {
            x: self.x - margin,
            y: self.y - margin,
            w: self.w + margin * 2.0,
            h: self.h + margin * 2.0,
        }
    }

    pub fn union(self, other: Self) -> Self {
        let min_x = self.left().min(other.left());
        let min_y = self.top().min(other.top());
        let max_x = self.right().max(other.right());
        let max_y = self.bottom().max(other.bottom());
        Self::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}

/// Top-level `.drawio` document containing one or more diagram pages.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub pages: Vec<Page>,
    pub host: String,
    pub version: String,
    pub compressed: bool,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            pages: vec![Page::new("page-1", "Page-1")],
            host: "diagrams-rs".to_string(),
            version: "26.0.0".to_string(),
            compressed: false,
        }
    }
}

impl Document {
    pub fn new_blank() -> Self {
        Self::default()
    }

    pub fn add_page(&mut self, name: impl Into<String>) -> usize {
        let idx = self.pages.len();
        let id = self.next_unique_page_id();
        self.pages.push(Page::new(id, name));
        idx
    }

    pub fn next_unique_page_id(&self) -> String {
        let mut n = self.pages.len() + 1;
        loop {
            let candidate = format!("page-{n}");
            if !self.pages.iter().any(|p| p.id == candidate) {
                return candidate;
            }
            n += 1;
        }
    }
}

/// A single `<diagram>` page inside an `<mxfile>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub model: GraphModel,
}

impl Page {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: GraphModel::default(),
        }
    }
}

/// Corresponds to `<mxGraphModel>` in draw.io XML.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphModel {
    pub grid: bool,
    pub grid_size: f32,
    pub guides: bool,
    pub tooltips: bool,
    pub connect: bool,
    pub arrows: bool,
    pub page_view: bool,
    pub page_scale: f32,
    pub page_width: f32,
    pub page_height: f32,
    pub math: bool,
    pub shadow: bool,
    pub background: Option<String>,
    pub cells: Vec<Cell>,
    next_id: u64,
}

impl Default for GraphModel {
    fn default() -> Self {
        Self {
            grid: true,
            grid_size: 10.0,
            guides: true,
            tooltips: true,
            connect: true,
            arrows: true,
            page_view: true,
            page_scale: 1.0,
            page_width: 827.0,
            page_height: 1169.0,
            math: false,
            shadow: false,
            background: None,
            cells: vec![
                Cell::root_layer_zero(),
                Cell::default_layer(),
            ],
            next_id: 2,
        }
    }
}

impl GraphModel {
    pub fn ensure_layers(&mut self) {
        if !self.cells.iter().any(|c| c.id == "0") {
            self.cells.insert(0, Cell::root_layer_zero());
        }
        if !self.cells.iter().any(|c| c.id == "1") {
            let pos = self
                .cells
                .iter()
                .position(|c| c.id == "0")
                .map(|i| i + 1)
                .unwrap_or(0);
            self.cells.insert(pos, Cell::default_layer());
        }
        self.recompute_next_id();
    }

    pub fn recompute_next_id(&mut self) {
        let mut max_num = 1u64;
        for c in &self.cells {
            if let Ok(n) = c.id.parse::<u64>() {
                max_num = max_num.max(n);
            } else if let Some(tail) = c.id.rsplit('-').next()
                && let Ok(n) = tail.parse::<u64>()
            {
                max_num = max_num.max(n);
            }
        }
        self.next_id = self.next_id.max(max_num + 1);
    }

    pub fn alloc_id(&mut self) -> String {
        loop {
            let candidate = self.next_id.to_string();
            self.next_id += 1;
            if !self.cells.iter().any(|c| c.id == candidate) {
                return candidate;
            }
        }
    }

    pub fn default_parent_id(&self) -> String {
        self.cells
            .iter()
            .find(|c| c.kind == CellKind::Layer && c.parent.as_deref() == Some("0"))
            .map(|c| c.id.clone())
            .unwrap_or_else(|| "1".to_string())
    }

    pub fn cell(&self, id: &str) -> Option<&Cell> {
        self.cells.iter().find(|c| c.id == id)
    }

    pub fn cell_mut(&mut self, id: &str) -> Option<&mut Cell> {
        self.cells.iter_mut().find(|c| c.id == id)
    }

    pub fn cell_index(&self, id: &str) -> Option<usize> {
        self.cells.iter().position(|c| c.id == id)
    }

    pub fn add_vertex(
        &mut self,
        value: impl Into<String>,
        style_raw: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> String {
        let id = self.alloc_id();
        let parent = self.default_parent_id();
        let cell = Cell {
            id: id.clone(),
            parent: Some(parent),
            kind: CellKind::Vertex,
            value: value.into(),
            style: CellStyle::parse(style_raw),
            geometry: Geometry {
                x,
                y,
                width: w,
                height: h,
                ..Geometry::default()
            },
            source: None,
            target: None,
            connectable: true,
            visible: true,
            collapsed: false,
            locked: false,
            link: None,
            tooltip: None,
            extra_attrs: BTreeMap::new(),
        };
        self.cells.push(cell);
        id
    }

    pub fn add_edge(
        &mut self,
        value: impl Into<String>,
        style_raw: &str,
        source: Option<String>,
        target: Option<String>,
        source_point: Option<Point>,
        target_point: Option<Point>,
    ) -> String {
        let id = self.alloc_id();
        let parent = self.default_parent_id();
        let cell = Cell {
            id: id.clone(),
            parent: Some(parent),
            kind: CellKind::Edge,
            value: value.into(),
            style: CellStyle::parse(style_raw),
            geometry: Geometry {
                relative: true,
                source_point,
                target_point,
                ..Geometry::default()
            },
            source,
            target,
            connectable: true,
            visible: true,
            collapsed: false,
            locked: false,
            link: None,
            tooltip: None,
            extra_attrs: BTreeMap::new(),
        };
        self.cells.push(cell);
        id
    }

    /// Removes the given cell IDs, plus detaches dangling edge refs (or deletes edges whose vertex is deleted? draw.io keeps or deletes connected edges; deleting connected edges avoids orphan arrows only if both or user selected—let's remove edges connected to deleted vertices).
    pub fn remove_cells(&mut self, ids: &[String]) {
        let id_set: std::collections::HashSet<&str> = ids.iter().map(String::as_str).collect();
        self.cells.retain(|c| {
            if c.kind == CellKind::Root || c.kind == CellKind::Layer {
                return true;
            }
            if id_set.contains(c.id.as_str()) {
                return false;
            }
            if c.kind == CellKind::Edge {
                let s_gone = c.source.as_deref().is_some_and(|s| id_set.contains(s));
                let t_gone = c.target.as_deref().is_some_and(|t| id_set.contains(t));
                if s_gone || t_gone {
                    return false;
                }
            }
            true
        });
    }

    pub fn bring_to_front(&mut self, ids: &[String]) {
        let mut moving = Vec::new();
        let mut rest = Vec::new();
        for c in self.cells.drain(..) {
            if c.is_drawable() && ids.contains(&c.id) {
                moving.push(c);
            } else {
                rest.push(c);
            }
        }
        rest.extend(moving);
        self.cells = rest;
    }

    pub fn send_to_back(&mut self, ids: &[String]) {
        let mut header = Vec::new();
        let mut moving = Vec::new();
        let mut rest = Vec::new();
        for c in self.cells.drain(..) {
            if !c.is_drawable() {
                header.push(c);
            } else if ids.contains(&c.id) {
                moving.push(c);
            } else {
                rest.push(c);
            }
        }
        header.extend(moving);
        header.extend(rest);
        self.cells = header;
    }

    pub fn bring_forward(&mut self, ids: &[String]) {
        if self.cells.len() < 2 {
            return;
        }
        for i in (0..self.cells.len() - 1).rev() {
            let cur_sel = self.cells[i].is_drawable() && ids.contains(&self.cells[i].id);
            let next_sel = self.cells[i + 1].is_drawable() && ids.contains(&self.cells[i + 1].id);
            if cur_sel && !next_sel && self.cells[i + 1].is_drawable() {
                self.cells.swap(i, i + 1);
            }
        }
    }

    pub fn send_backward(&mut self, ids: &[String]) {
        for i in 1..self.cells.len() {
            let cur_sel = self.cells[i].is_drawable() && ids.contains(&self.cells[i].id);
            let prev_sel = self.cells[i - 1].is_drawable() && ids.contains(&self.cells[i - 1].id);
            if cur_sel && !prev_sel && self.cells[i - 1].is_drawable() {
                self.cells.swap(i, i - 1);
            }
        }
    }

    pub fn drawable_bounds(&self) -> Option<Rect> {
        let mut acc: Option<Rect> = None;
        for c in &self.cells {
            if !c.is_drawable() || !c.visible {
                continue;
            }
            let r = match c.kind {
                CellKind::Vertex => crate::routing::cell_abs_rect(self, &c.id)?,
                CellKind::Edge => {
                    let pts = crate::routing::route_edge(self, c);
                    let mut er: Option<Rect> = None;
                    for p in pts {
                        let pr = Rect::new(p.x, p.y, 0.0, 0.0);
                        er = Some(er.map_or(pr, |e| e.union(pr)));
                    }
                    er?
                }
                _ => continue,
            };
            acc = Some(acc.map_or(r, |a| a.union(r)));
        }
        acc
    }

    /// Very simple clean top-to-bottom or layered layout helper for Extras -> Auto Layout.
    pub fn auto_layout_hierarchical(&mut self) {
        let vertex_ids: Vec<String> = self
            .cells
            .iter()
            .filter(|c| c.kind == CellKind::Vertex && c.visible)
            .map(|c| c.id.clone())
            .collect();
        if vertex_ids.is_empty() {
            return;
        }
        let mut indegree: BTreeMap<String, usize> =
            vertex_ids.iter().map(|id| (id.clone(), 0)).collect();
        let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for c in &self.cells {
            if c.kind == CellKind::Edge
                && let (Some(s), Some(t)) = (&c.source, &c.target)
                && indegree.contains_key(s)
                && indegree.contains_key(t)
                && s != t
            {
                adj.entry(s.clone()).or_default().push(t.clone());
                *indegree.entry(t.clone()).or_insert(0) += 1;
            }
        }
        let mut layer: BTreeMap<String, usize> = BTreeMap::new();
        let mut queue: Vec<String> = indegree
            .iter()
            .filter(|(_, d)| **d == 0)
            .map(|(k, _)| k.clone())
            .collect();
        if queue.is_empty() {
            queue.push(vertex_ids[0].clone());
        }
        for id in &queue {
            layer.insert(id.clone(), 0);
        }
        let mut idx = 0;
        while idx < queue.len() {
            let u = queue[idx].clone();
            idx += 1;
            let lu = layer.get(&u).copied().unwrap_or(0);
            if let Some(nexts) = adj.get(&u) {
                for v in nexts {
                    let entry = layer.entry(v.clone()).or_insert(0);
                    if lu + 1 > *entry && lu + 1 < vertex_ids.len() {
                        *entry = lu + 1;
                    }
                    if let Some(d) = indegree.get_mut(v) {
                        *d = d.saturating_sub(1);
                        if *d == 0 && !queue.contains(v) {
                            queue.push(v.clone());
                        }
                    }
                }
            }
        }
        for id in &vertex_ids {
            layer.entry(id.clone()).or_insert(0);
        }
        let mut rows: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for id in &vertex_ids {
            rows.entry(*layer.get(id).unwrap_or(&0))
                .or_default()
                .push(id.clone());
        }
        let h_gap = 60.0;
        let v_gap = 70.0;
        let center_x = self.page_width * 0.5;
        let mut y = 60.0;
        for (_, row_ids) in rows {
            let total_w: f32 = row_ids
                .iter()
                .filter_map(|id| self.cell(id).map(|c| c.geometry.width))
                .sum::<f32>()
                + h_gap * row_ids.len().saturating_sub(1) as f32;
            let mut max_h = 40.0f32;
            let mut x = (center_x - total_w * 0.5).max(40.0);
            for id in row_ids {
                if let Some(cell) = self.cell_mut(&id) {
                    cell.geometry.x = x;
                    cell.geometry.y = y;
                    x += cell.geometry.width + h_gap;
                    max_h = max_h.max(cell.geometry.height);
                }
            }
            y += max_h + v_gap;
        }
        // Clear old manual waypoints so edges re-route cleanly.
        for c in &mut self.cells {
            if c.kind == CellKind::Edge {
                c.geometry.points.clear();
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellKind {
    Root,
    Layer,
    Vertex,
    Edge,
}

/// Corresponds to `<mxCell>` (or unwrapped `<object>`/`<UserObject>`).
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub id: String,
    pub parent: Option<String>,
    pub kind: CellKind,
    pub value: String,
    pub style: CellStyle,
    pub geometry: Geometry,
    pub source: Option<String>,
    pub target: Option<String>,
    pub connectable: bool,
    pub visible: bool,
    pub collapsed: bool,
    pub locked: bool,
    pub link: Option<String>,
    pub tooltip: Option<String>,
    pub extra_attrs: BTreeMap<String, String>,
}

impl Cell {
    pub fn root_layer_zero() -> Self {
        Self {
            id: "0".to_string(),
            parent: None,
            kind: CellKind::Root,
            value: String::new(),
            style: CellStyle::default(),
            geometry: Geometry::default(),
            source: None,
            target: None,
            connectable: true,
            visible: true,
            collapsed: false,
            locked: false,
            link: None,
            tooltip: None,
            extra_attrs: BTreeMap::new(),
        }
    }

    pub fn default_layer() -> Self {
        Self {
            id: "1".to_string(),
            parent: Some("0".to_string()),
            kind: CellKind::Layer,
            value: String::new(),
            style: CellStyle::default(),
            geometry: Geometry::default(),
            source: None,
            target: None,
            connectable: true,
            visible: true,
            collapsed: false,
            locked: false,
            link: None,
            tooltip: None,
            extra_attrs: BTreeMap::new(),
        }
    }

    pub fn is_drawable(&self) -> bool {
        matches!(self.kind, CellKind::Vertex | CellKind::Edge)
    }

    /// Plain text representation of `value` (converts `<br>`, `<div>`, `<p>`, HTML entities).
    pub fn plain_label(&self) -> String {
        html_to_plain_text(&self.value)
    }

    pub fn set_plain_label(&mut self, text: &str) {
        if self.style.get("html") == Some("1") {
            let escaped = text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('\n', "<br>");
            self.value = escaped;
        } else {
            self.value = text.to_string();
        }
    }
}

/// Converts simple draw.io HTML labels to plain lines for crisp native rendering.
pub fn html_to_plain_text(raw: &str) -> String {
    if !raw.contains('<') && !raw.contains('&') {
        return raw.to_string();
    }
    let mut s = raw.to_string();
    for pat in ["<br/>", "<br />", "<br>", "<BR/>", "<BR />", "<BR>"] {
        s = s.replace(pat, "\n");
    }
    for pat in ["</div>", "</p>", "</li>", "</h1>", "</h2>", "</h3>"] {
        s = s.replace(pat, "\n");
    }
    for pat in ["<hr>", "<hr/>", "<hr />"] {
        s = s.replace(pat, "\n---\n");
    }
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    decoded.trim_end_matches('\n').to_string()
}

/// Corresponds to `<mxGeometry>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub relative: bool,
    pub source_point: Option<Point>,
    pub target_point: Option<Point>,
    pub offset: Option<Point>,
    pub points: Vec<Point>,
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 120.0,
            height: 60.0,
            relative: false,
            source_point: None,
            target_point: None,
            offset: None,
            points: Vec::new(),
        }
    }
}

/// Parsed draw.io style string (`key=value;key2=value2;`) preserving unknown keys and ordering.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CellStyle {
    /// Base style name if the style starts with a bare identifier like `ellipse;...`
    pub base_name: Option<String>,
    pub entries: BTreeMap<String, String>,
}

impl CellStyle {
    pub fn parse(raw: &str) -> Self {
        let mut style = Self::default();
        for part in raw.split(';') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                style.entries.insert(k.trim().to_string(), v.trim().to_string());
            } else if style.base_name.is_none() {
                style.base_name = Some(trimmed.to_string());
            } else {
                style.entries.insert(trimmed.to_string(), "1".to_string());
            }
        }
        style
    }

    pub fn serialize(&self) -> String {
        let mut parts = Vec::new();
        if let Some(base) = &self.base_name
            && !base.is_empty()
        {
            parts.push(base.clone());
        }
        for (k, v) in &self.entries {
            parts.push(format!("{k}={v}"));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("{};", parts.join(";"))
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.entries.insert(key.to_string(), value.into());
    }

    pub fn remove(&mut self, key: &str) {
        self.entries.remove(key);
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.get(key) {
            Some("1") | Some("true") => true,
            Some("0") | Some("false") => false,
            _ => default,
        }
    }

    pub fn get_f32(&self, key: &str, default: f32) -> f32 {
        self.get(key)
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(default)
    }

    pub fn shape_kind(&self) -> ShapeKind {
        let raw = self
            .get("shape")
            .or(self.base_name.as_deref())
            .unwrap_or("rectangle");
        let lower = raw.to_ascii_lowercase();
        if lower == "text" {
            return ShapeKind::Text;
        }
        match lower.as_str() {
            "ellipse" => ShapeKind::Ellipse,
            "rhombus" => ShapeKind::Rhombus,
            "triangle" => ShapeKind::Triangle,
            "parallelogram" => ShapeKind::Parallelogram,
            "hexagon" => ShapeKind::Hexagon,
            "trapezoid" => ShapeKind::Trapezoid,
            "cylinder" | "cylinder3" | "datastore" => ShapeKind::Cylinder,
            "document" => ShapeKind::Document,
            "cloud" => ShapeKind::Cloud,
            "note" | "note2" => ShapeKind::Note,
            "umlactor" | "actor" => ShapeKind::Actor,
            "swimlane" => ShapeKind::Swimlane,
            "step" => ShapeKind::Step,
            "callout" => ShapeKind::Callout,
            "cube" => ShapeKind::Cube,
            "process" => ShapeKind::Process,
            "card" => ShapeKind::Card,
            "tape" => ShapeKind::Tape,
            "internalstorage" => ShapeKind::InternalStorage,
            "offpageconnector" => ShapeKind::OffPage,
            "or" => ShapeKind::OrGate,
            "sumellipse" => ShapeKind::SumGate,
            "line" => ShapeKind::Line,
            "flexarrow" | "singleArrow" | "singleArrow2" | "arrow" => ShapeKind::BlockArrow,
            "mxgraph.flowchart.start_1"
            | "mxgraph.flowchart.start_2"
            | "mxgraph.flowchart.terminator" => ShapeKind::Terminator,
            "mxgraph.flowchart.decision" => ShapeKind::Rhombus,
            "mxgraph.flowchart.database" => ShapeKind::Cylinder,
            "mxgraph.flowchart.document" => ShapeKind::Document,
            "mxgraph.flowchart.multi-document" => ShapeKind::MultiDocument,
            "mxgraph.flowchart.manual_input" => ShapeKind::ManualInput,
            "mxgraph.flowchart.delay" => ShapeKind::Delay,
            "mxgraph.flowchart.display" => ShapeKind::Display,
            "mxgraph.flowchart.predefined_process" => ShapeKind::Process,
            "mxgraph.flowchart.data" => ShapeKind::Parallelogram,
            "mxgraph.flowchart.preparation" => ShapeKind::Hexagon,
            "mxgraph.flowchart.stored_data" => ShapeKind::Tape,
            "mxgraph.flowchart.internal_storage" => ShapeKind::InternalStorage,
            "mxgraph.flowchart.off-page_reference" => ShapeKind::OffPage,
            "mxgraph.basic.star" => ShapeKind::Star,
            "mxgraph.uml.actor" => ShapeKind::Actor,
            _ => {
                if self.get("fillColor") == Some("none")
                    && self.get("strokeColor") == Some("none")
                    && self.base_name.as_deref() == Some("text")
                {
                    ShapeKind::Text
                } else {
                    ShapeKind::Rectangle
                }
            }
        }
    }

    pub fn set_shape_kind(&mut self, kind: ShapeKind) {
        self.base_name = None;
        self.remove("shape");
        match kind {
            ShapeKind::Rectangle => {}
            ShapeKind::Text => {
                self.base_name = Some("text".to_string());
                self.set("fillColor", "none");
                self.set("strokeColor", "none");
            }
            ShapeKind::Ellipse => {
                self.base_name = Some("ellipse".to_string());
            }
            ShapeKind::Rhombus => {
                self.base_name = Some("rhombus".to_string());
            }
            ShapeKind::Triangle => {
                self.base_name = Some("triangle".to_string());
            }
            ShapeKind::Parallelogram => self.set("shape", "parallelogram"),
            ShapeKind::Hexagon => self.set("shape", "hexagon"),
            ShapeKind::Trapezoid => self.set("shape", "trapezoid"),
            ShapeKind::Cylinder => self.set("shape", "cylinder3"),
            ShapeKind::Document => self.set("shape", "document"),
            ShapeKind::MultiDocument => self.set("shape", "mxgraph.flowchart.multi-document"),
            ShapeKind::Cloud => {
                self.base_name = Some("ellipse".to_string());
                self.set("shape", "cloud");
            }
            ShapeKind::Note => self.set("shape", "note"),
            ShapeKind::Actor => self.set("shape", "umlActor"),
            ShapeKind::Swimlane => {
                self.base_name = Some("swimlane".to_string());
                if self.get("startSize").is_none() {
                    self.set("startSize", "26");
                }
            }
            ShapeKind::Step => self.set("shape", "step"),
            ShapeKind::Callout => self.set("shape", "callout"),
            ShapeKind::Cube => self.set("shape", "cube"),
            ShapeKind::Process => self.set("shape", "process"),
            ShapeKind::Card => self.set("shape", "card"),
            ShapeKind::Tape => self.set("shape", "tape"),
            ShapeKind::InternalStorage => self.set("shape", "internalStorage"),
            ShapeKind::OffPage => self.set("shape", "offPageConnector"),
            ShapeKind::OrGate => self.set("shape", "or"),
            ShapeKind::SumGate => self.set("shape", "sumEllipse"),
            ShapeKind::Line => self.set("shape", "line"),
            ShapeKind::BlockArrow => self.set("shape", "singleArrow"),
            ShapeKind::Terminator => self.set("shape", "mxgraph.flowchart.terminator"),
            ShapeKind::ManualInput => self.set("shape", "mxgraph.flowchart.manual_input"),
            ShapeKind::Delay => self.set("shape", "mxgraph.flowchart.delay"),
            ShapeKind::Display => self.set("shape", "mxgraph.flowchart.display"),
            ShapeKind::Star => self.set("shape", "mxgraph.basic.star"),
        }
    }

    pub fn is_rounded(&self) -> bool {
        self.get_bool("rounded", false)
    }

    pub fn arc_size_ratio(&self) -> f32 {
        (self.get_f32("arcSize", 15.0) / 100.0).clamp(0.0, 0.5)
    }

    pub fn stroke_width(&self) -> f32 {
        self.get_f32("strokeWidth", 1.0).max(0.0)
    }

    pub fn opacity(&self) -> f32 {
        (self.get_f32("opacity", 100.0) / 100.0).clamp(0.0, 1.0)
    }

    pub fn rotation_deg(&self) -> f32 {
        self.get_f32("rotation", 0.0)
    }

    pub fn shadow(&self) -> bool {
        self.get_bool("shadow", false)
    }

    pub fn glass(&self) -> bool {
        self.get_bool("glass", false)
    }

    pub fn dash_style(&self) -> DashStyle {
        if !self.get_bool("dashed", false) {
            return DashStyle::Solid;
        }
        match self.get("dashPattern") {
            Some(p) if p.starts_with("1 ") || p.starts_with("2 ") => DashStyle::Dotted,
            _ => DashStyle::Dashed,
        }
    }

    pub fn set_dash_style(&mut self, dash: DashStyle) {
        match dash {
            DashStyle::Solid => {
                self.remove("dashed");
                self.remove("dashPattern");
            }
            DashStyle::Dashed => {
                self.set("dashed", "1");
                self.remove("dashPattern");
            }
            DashStyle::Dotted => {
                self.set("dashed", "1");
                self.set("dashPattern", "1 3");
            }
        }
    }

    pub fn font_size(&self, default: f32) -> f32 {
        self.get_f32("fontSize", default).clamp(4.0, 200.0)
    }

    pub fn font_family(&self) -> &str {
        self.get("fontFamily").unwrap_or("Helvetica")
    }

    /// bitmask: 1=bold, 2=italic, 4=underline, 8=strikethrough
    pub fn font_style_flags(&self) -> u8 {
        self.get("fontStyle")
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or(0)
    }

    pub fn is_bold(&self) -> bool {
        self.font_style_flags() & 1 != 0
    }
    pub fn is_italic(&self) -> bool {
        self.font_style_flags() & 2 != 0
    }
    pub fn is_underline(&self) -> bool {
        self.font_style_flags() & 4 != 0
    }
    pub fn is_strikethrough(&self) -> bool {
        self.font_style_flags() & 8 != 0
    }

    pub fn toggle_font_flag(&mut self, bit: u8) {
        let next = self.font_style_flags() ^ bit;
        self.set("fontStyle", next.to_string());
    }

    pub fn h_align(&self) -> HAlign {
        match self.get("align") {
            Some("left") => HAlign::Left,
            Some("right") => HAlign::Right,
            _ => {
                if self.shape_kind() == ShapeKind::Text {
                    HAlign::Left
                } else {
                    HAlign::Center
                }
            }
        }
    }

    pub fn v_align(&self) -> VAlign {
        match self.get("verticalAlign") {
            Some("top") => VAlign::Top,
            Some("bottom") => VAlign::Bottom,
            _ => {
                if self.shape_kind() == ShapeKind::Text {
                    VAlign::Top
                } else if self.shape_kind() == ShapeKind::Swimlane {
                    VAlign::Top
                } else {
                    VAlign::Middle
                }
            }
        }
    }

    pub fn word_wrap(&self) -> bool {
        match self.get("whiteSpace") {
            Some("wrap") => true,
            Some("nowrap") => false,
            _ => true,
        }
    }

    pub fn edge_style(&self) -> EdgeStyle {
        if self.get_bool("curved", false) {
            return EdgeStyle::Curved;
        }
        match self.get("edgeStyle") {
            Some("orthogonalEdgeStyle")
            | Some("elbowEdgeStyle")
            | Some("entityRelationEdgeStyle")
            | Some("segmentEdgeStyle") => EdgeStyle::Orthogonal,
            _ => EdgeStyle::Straight,
        }
    }

    pub fn set_edge_style(&mut self, style: EdgeStyle) {
        match style {
            EdgeStyle::Straight => {
                self.set("edgeStyle", "none");
                self.remove("curved");
            }
            EdgeStyle::Orthogonal => {
                self.set("edgeStyle", "orthogonalEdgeStyle");
                self.remove("curved");
            }
            EdgeStyle::Curved => {
                self.set("edgeStyle", "orthogonalEdgeStyle");
                self.set("curved", "1");
            }
        }
    }

    pub fn start_arrow(&self) -> ArrowHead {
        ArrowHead::parse(self.get("startArrow").unwrap_or("none"))
    }

    pub fn end_arrow(&self) -> ArrowHead {
        ArrowHead::parse(self.get("endArrow").unwrap_or("classic"))
    }

    pub fn start_fill(&self) -> bool {
        self.get_bool("startFill", true)
    }

    pub fn end_fill(&self) -> bool {
        self.get_bool("endFill", true)
    }

    pub fn start_size(&self) -> f32 {
        self.get_f32("startSize", 6.0).clamp(2.0, 40.0)
    }

    pub fn end_size(&self) -> f32 {
        self.get_f32("endSize", 8.0).clamp(2.0, 40.0)
    }

    pub fn swimlane_header_size(&self) -> f32 {
        self.get_f32("startSize", 26.0).clamp(14.0, 120.0)
    }

    pub fn spacing(&self) -> f32 {
        self.get_f32("spacing", 4.0).clamp(0.0, 40.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Rectangle,
    Text,
    Ellipse,
    Rhombus,
    Triangle,
    Parallelogram,
    Hexagon,
    Trapezoid,
    Cylinder,
    Document,
    MultiDocument,
    Cloud,
    Note,
    Actor,
    Swimlane,
    Step,
    Callout,
    Cube,
    Process,
    Card,
    Tape,
    InternalStorage,
    OffPage,
    OrGate,
    SumGate,
    Line,
    BlockArrow,
    Terminator,
    ManualInput,
    Delay,
    Display,
    Star,
}

impl ShapeKind {
    pub const ALL: &[Self] = &[
        Self::Rectangle,
        Self::Text,
        Self::Ellipse,
        Self::Rhombus,
        Self::Triangle,
        Self::Parallelogram,
        Self::Hexagon,
        Self::Trapezoid,
        Self::Cylinder,
        Self::Document,
        Self::MultiDocument,
        Self::Cloud,
        Self::Note,
        Self::Actor,
        Self::Swimlane,
        Self::Step,
        Self::Callout,
        Self::Cube,
        Self::Process,
        Self::Card,
        Self::Tape,
        Self::InternalStorage,
        Self::OffPage,
        Self::Terminator,
        Self::ManualInput,
        Self::Delay,
        Self::Display,
        Self::Star,
        Self::OrGate,
        Self::SumGate,
        Self::Line,
        Self::BlockArrow,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Rectangle => "Rectangle",
            Self::Text => "Text",
            Self::Ellipse => "Ellipse",
            Self::Rhombus => "Diamond",
            Self::Triangle => "Triangle",
            Self::Parallelogram => "Parallelogram",
            Self::Hexagon => "Hexagon",
            Self::Trapezoid => "Trapezoid",
            Self::Cylinder => "Cylinder",
            Self::Document => "Document",
            Self::MultiDocument => "Multi-Doc",
            Self::Cloud => "Cloud",
            Self::Note => "Note",
            Self::Actor => "Actor",
            Self::Swimlane => "Swimlane",
            Self::Step => "Step",
            Self::Callout => "Callout",
            Self::Cube => "Cube",
            Self::Process => "Process",
            Self::Card => "Card",
            Self::Tape => "Tape",
            Self::InternalStorage => "Internal Storage",
            Self::OffPage => "Off-Page",
            Self::OrGate => "Or",
            Self::SumGate => "Sum",
            Self::Line => "Line",
            Self::BlockArrow => "Block Arrow",
            Self::Terminator => "Terminator",
            Self::ManualInput => "Manual Input",
            Self::Delay => "Delay",
            Self::Display => "Display",
            Self::Star => "Star",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashStyle {
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeStyle {
    Straight,
    Orthogonal,
    Curved,
}

impl EdgeStyle {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Straight => "Straight",
            Self::Orthogonal => "Orthogonal",
            Self::Curved => "Curved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowHead {
    None,
    Classic,
    Block,
    Open,
    Oval,
    Diamond,
    DiamondThin,
}

impl ArrowHead {
    pub const ALL: &[Self] = &[
        Self::None,
        Self::Classic,
        Self::Block,
        Self::Open,
        Self::Oval,
        Self::Diamond,
        Self::DiamondThin,
    ];

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "" => Self::None,
            "block" | "blockthin" => Self::Block,
            "open" | "openthin" => Self::Open,
            "oval" => Self::Oval,
            "diamond" => Self::Diamond,
            "diamondthin" => Self::DiamondThin,
            _ => Self::Classic,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Classic => "classic",
            Self::Block => "block",
            Self::Open => "open",
            Self::Oval => "oval",
            Self::Diamond => "diamond",
            Self::DiamondThin => "diamondThin",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Classic => "Classic",
            Self::Block => "Block",
            Self::Open => "Open",
            Self::Oval => "Oval",
            Self::Diamond => "Diamond",
            Self::DiamondThin => "Diamond Thin",
        }
    }
}
