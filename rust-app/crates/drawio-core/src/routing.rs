use crate::model::{Cell, CellKind, EdgeStyle, GraphModel, Point, Rect, ShapeKind};

/// Resolves absolute diagram-space bounding box of a vertex, walking parent offsets if nested.
pub fn cell_abs_rect(model: &GraphModel, id: &str) -> Option<Rect> {
    let cell = model.cell(id)?;
    if cell.kind != CellKind::Vertex {
        return None;
    }
    let mut x = cell.geometry.x;
    let mut y = cell.geometry.y;
    let w = cell.geometry.width.max(4.0);
    let h = cell.geometry.height.max(4.0);

    let mut parent_id = cell.parent.as_deref();
    let mut guard = 0;
    while let Some(pid) = parent_id
        && guard < 32
    {
        guard += 1;
        if let Some(p) = model.cell(pid) {
            if p.kind == CellKind::Vertex {
                x += p.geometry.x;
                y += p.geometry.y;
                parent_id = p.parent.as_deref();
            } else {
                break;
            }
        } else {
            break;
        }
    }

    Some(Rect::new(x, y, w, h))
}

/// Four cardinal connection ports (North, East, South, West) for a vertex.
pub fn cell_ports(rect: Rect) -> [Point; 4] {
    [
        Point::new(rect.x + rect.w * 0.5, rect.y),          // North
        Point::new(rect.x + rect.w, rect.y + rect.h * 0.5), // East
        Point::new(rect.x + rect.w * 0.5, rect.y + rect.h), // South
        Point::new(rect.x, rect.y + rect.h * 0.5),          // West
    ]
}

/// Computes perimeter anchor point of a shape facing `target`.
pub fn anchor_point(rect: Rect, shape: ShapeKind, target: Point) -> Point {
    let c = rect.center();
    let dx = target.x - c.x;
    let dy = target.y - c.y;
    if dx.abs() < 0.001 && dy.abs() < 0.001 {
        return Point::new(rect.x + rect.w, c.y);
    }

    let hw = (rect.w * 0.5).max(1.0);
    let hh = (rect.h * 0.5).max(1.0);

    match shape {
        ShapeKind::Ellipse | ShapeKind::OrGate | ShapeKind::SumGate => {
            let norm = ((dx / hw).powi(2) + (dy / hh).powi(2)).sqrt().max(0.0001);
            Point::new(c.x + dx / norm, c.y + dy / norm)
        }
        ShapeKind::Rhombus => {
            let norm = ((dx.abs() / hw) + (dy.abs() / hh)).max(0.0001);
            Point::new(c.x + dx / norm, c.y + dy / norm)
        }
        _ => {
            let sx = if dx.abs() > 0.0001 {
                hw / dx.abs()
            } else {
                f32::INFINITY
            };
            let sy = if dy.abs() > 0.0001 {
                hh / dy.abs()
            } else {
                f32::INFINITY
            };
            let s = sx.min(sy);
            Point::new(c.x + dx * s, c.y + dy * s)
        }
    }
}

/// Picks the best cardinal port index (0=N,1=E,2=S,3=W) on `rect` facing `toward`.
fn best_port_index(rect: Rect, toward: Point) -> usize {
    let c = rect.center();
    let dx = (toward.x - c.x) / rect.w.max(1.0);
    let dy = (toward.y - c.y) / rect.h.max(1.0);
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 { 1 } else { 3 }
    } else if dy >= 0.0 {
        2
    } else {
        0
    }
}

/// Returns `(exit_point, entry_point)` and whether explicit exit/entry hints were present.
pub fn edge_endpoints(model: &GraphModel, edge: &Cell) -> (Point, Point) {
    let src_rect = edge.source.as_deref().and_then(|id| cell_abs_rect(model, id));
    let tgt_rect = edge.target.as_deref().and_then(|id| cell_abs_rect(model, id));

    let src_shape = edge
        .source
        .as_deref()
        .and_then(|id| model.cell(id))
        .map(|c| c.style.shape_kind())
        .unwrap_or(ShapeKind::Rectangle);
    let tgt_shape = edge
        .target
        .as_deref()
        .and_then(|id| model.cell(id))
        .map(|c| c.style.shape_kind())
        .unwrap_or(ShapeKind::Rectangle);

    let first_wp = edge.geometry.points.first().copied();
    let last_wp = edge.geometry.points.last().copied();

    let exit_rel = match (
        edge.style.get("exitX").and_then(|s| s.parse::<f32>().ok()),
        edge.style.get("exitY").and_then(|s| s.parse::<f32>().ok()),
    ) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };
    let entry_rel = match (
        edge.style.get("entryX").and_then(|s| s.parse::<f32>().ok()),
        edge.style.get("entryY").and_then(|s| s.parse::<f32>().ok()),
    ) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };

    let tgt_hint = last_wp
        .or_else(|| tgt_rect.map(Rect::center))
        .or(edge.geometry.target_point)
        .unwrap_or(Point::new(200.0, 100.0));
    let src_hint = first_wp
        .or_else(|| src_rect.map(Rect::center))
        .or(edge.geometry.source_point)
        .unwrap_or(Point::new(100.0, 100.0));

    let is_ortho = edge.style.edge_style() == EdgeStyle::Orthogonal;

    let start = if let Some(r) = src_rect {
        if let Some((rx, ry)) = exit_rel {
            Point::new(r.x + r.w * rx, r.y + r.h * ry)
        } else if is_ortho && edge.geometry.points.is_empty() {
            let p_idx = best_port_index(r, tgt_hint);
            cell_ports(r)[p_idx]
        } else {
            anchor_point(r, src_shape, first_wp.unwrap_or(tgt_hint))
        }
    } else {
        edge.geometry.source_point.unwrap_or(src_hint)
    };

    let end = if let Some(r) = tgt_rect {
        if let Some((rx, ry)) = entry_rel {
            Point::new(r.x + r.w * rx, r.y + r.h * ry)
        } else if is_ortho && edge.geometry.points.is_empty() {
            let p_idx = best_port_index(r, src_hint);
            cell_ports(r)[p_idx]
        } else {
            anchor_point(r, tgt_shape, last_wp.unwrap_or(src_hint))
        }
    } else {
        edge.geometry.target_point.unwrap_or(tgt_hint)
    };

    (start, end)
}

pub fn edge_waypoints_abs(edge: &Cell) -> Vec<Point> {
    edge.geometry.points.clone()
}

/// Computes the full polyline points for an edge (straight, orthogonal elbow, or sampled Bézier curve).
pub fn route_edge(model: &GraphModel, edge: &Cell) -> Vec<Point> {
    let (start, end) = edge_endpoints(model, edge);
    let wps = &edge.geometry.points;

    match edge.style.edge_style() {
        EdgeStyle::Straight => {
            let mut pts = Vec::with_capacity(wps.len() + 2);
            pts.push(start);
            pts.extend_from_slice(wps);
            pts.push(end);
            pts
        }
        EdgeStyle::Curved => {
            let mut ctrl = Vec::with_capacity(wps.len() + 2);
            ctrl.push(start);
            ctrl.extend_from_slice(wps);
            ctrl.push(end);
            sample_curved_path(&ctrl)
        }
        EdgeStyle::Orthogonal => {
            if !wps.is_empty() {
                let mut pts = Vec::with_capacity(wps.len() + 2);
                pts.push(start);
                pts.extend_from_slice(wps);
                pts.push(end);
                return pts;
            }
            let src_dir = edge
                .source
                .as_deref()
                .and_then(|id| cell_abs_rect(model, id))
                .map(|r| outward_dir(r, start));
            let tgt_dir = edge
                .target
                .as_deref()
                .and_then(|id| cell_abs_rect(model, id))
                .map(|r| outward_dir(r, end));
            route_orthogonal(start, end, src_dir, tgt_dir)
        }
    }
}

fn outward_dir(rect: Rect, p: Point) -> (f32, f32) {
    let dl = (p.x - rect.left()).abs();
    let dr = (p.x - rect.right()).abs();
    let dt = (p.y - rect.top()).abs();
    let db = (p.y - rect.bottom()).abs();
    let m = dl.min(dr).min(dt).min(db);
    if (m - dt).abs() < 0.01 {
        (0.0, -1.0)
    } else if (m - db).abs() < 0.01 {
        (0.0, 1.0)
    } else if (m - dl).abs() < 0.01 {
        (-1.0, 0.0)
    } else {
        (1.0, 0.0)
    }
}

fn route_orthogonal(
    start: Point,
    end: Point,
    src_dir: Option<(f32, f32)>,
    tgt_dir: Option<(f32, f32)>,
) -> Vec<Point> {
    if (start.x - end.x).abs() < 1.0 || (start.y - end.y).abs() < 1.0 {
        return vec![start, end];
    }

    let sdir = src_dir.unwrap_or_else(|| {
        if (end.x - start.x).abs() >= (end.y - start.y).abs() {
            if end.x >= start.x { (1.0, 0.0) } else { (-1.0, 0.0) }
        } else if end.y >= start.y {
            (0.0, 1.0)
        } else {
            (0.0, -1.0)
        }
    });
    let tdir = tgt_dir.unwrap_or((-sdir.0, -sdir.1));

    let s_horiz = sdir.0.abs() > 0.5;
    let t_horiz = tdir.0.abs() > 0.5;

    let mut pts = vec![start];
    if s_horiz && t_horiz {
        let mid_x = (start.x + end.x) * 0.5;
        let same_side = (sdir.0 > 0.0 && end.x < start.x) || (sdir.0 < 0.0 && end.x > start.x);
        if same_side {
            let stub = 24.0;
            let p1 = Point::new(start.x + sdir.0 * stub, start.y);
            let p2 = Point::new(end.x + tdir.0 * stub, end.y);
            let mid_y = (start.y + end.y) * 0.5;
            pts.push(p1);
            pts.push(Point::new(p1.x, mid_y));
            pts.push(Point::new(p2.x, mid_y));
            pts.push(p2);
        } else {
            pts.push(Point::new(mid_x, start.y));
            pts.push(Point::new(mid_x, end.y));
        }
    } else if !s_horiz && !t_horiz {
        let mid_y = (start.y + end.y) * 0.5;
        let same_side = (sdir.1 > 0.0 && end.y < start.y) || (sdir.1 < 0.0 && end.y > start.y);
        if same_side {
            let stub = 24.0;
            let p1 = Point::new(start.x, start.y + sdir.1 * stub);
            let p2 = Point::new(end.x, end.y + tdir.1 * stub);
            let mid_x = (start.x + end.x) * 0.5;
            pts.push(p1);
            pts.push(Point::new(mid_x, p1.y));
            pts.push(Point::new(mid_x, p2.y));
            pts.push(p2);
        } else {
            pts.push(Point::new(start.x, mid_y));
            pts.push(Point::new(end.x, mid_y));
        }
    } else if s_horiz {
        pts.push(Point::new(end.x, start.y));
    } else {
        pts.push(Point::new(start.x, end.y));
    }
    pts.push(end);
    pts
}

fn sample_curved_path(ctrl: &[Point]) -> Vec<Point> {
    if ctrl.len() < 2 {
        return ctrl.to_vec();
    }
    let steps = 24;
    if ctrl.len() == 2 {
        let a = ctrl[0];
        let b = ctrl[1];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let (c1, c2) = if dx.abs() >= dy.abs() {
            (Point::new(a.x + dx * 0.5, a.y), Point::new(b.x - dx * 0.5, b.y))
        } else {
            (Point::new(a.x, a.y + dy * 0.5), Point::new(b.x, b.y - dy * 0.5))
        };
        return (0..=steps)
            .map(|i| cubic_bezier(a, c1, c2, b, i as f32 / steps as f32))
            .collect();
    }
    // Catmull-Rom smooth spline through waypoints.
    let mut out = Vec::new();
    for i in 0..ctrl.len() - 1 {
        let p0 = if i == 0 { ctrl[0] } else { ctrl[i - 1] };
        let p1 = ctrl[i];
        let p2 = ctrl[i + 1];
        let p3 = if i + 2 < ctrl.len() {
            ctrl[i + 2]
        } else {
            ctrl[ctrl.len() - 1]
        };
        let sub = 12;
        for s in 0..sub {
            let t = s as f32 / sub as f32;
            let c1 = Point::new(p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
            let c2 = Point::new(p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
            out.push(cubic_bezier(p1, c1, c2, p2, t));
        }
    }
    out.push(*ctrl.last().unwrap());
    out
}

fn cubic_bezier(p0: Point, p1: Point, p2: Point, p3: Point, t: f32) -> Point {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    let uuu = uu * u;
    let ttt = tt * t;
    Point::new(
        uuu * p0.x + 3.0 * uu * t * p1.x + 3.0 * u * tt * p2.x + ttt * p3.x,
        uuu * p0.y + 3.0 * uu * t * p1.y + 3.0 * u * tt * p2.y + ttt * p3.y,
    )
}

pub fn dist_point_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len_sq = abx * abx + aby * aby;
    if len_sq < 0.0001 {
        return p.dist(a);
    }
    let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len_sq).clamp(0.0, 1.0);
    let proj = Point::new(a.x + abx * t, a.y + aby * t);
    p.dist(proj)
}

pub fn dist_point_to_polyline(p: Point, pts: &[Point]) -> f32 {
    let mut best = f32::INFINITY;
    for w in pts.windows(2) {
        best = best.min(dist_point_to_segment(p, w[0], w[1]));
    }
    best
}

pub fn polyline_midpoint(pts: &[Point]) -> Point {
    if pts.is_empty() {
        return Point::default();
    }
    if pts.len() == 1 {
        return pts[0];
    }
    let mut total = 0.0f32;
    for w in pts.windows(2) {
        total += w[0].dist(w[1]);
    }
    let half = total * 0.5;
    let mut acc = 0.0f32;
    for w in pts.windows(2) {
        let len = w[0].dist(w[1]);
        if acc + len >= half && len > 0.0001 {
            let t = (half - acc) / len;
            return w[0].lerp(w[1], t);
        }
        acc += len;
    }
    pts[pts.len() / 2]
}

/// Top-most hit test at diagram coordinate `p`.
pub fn hit_test_cell(model: &GraphModel, p: Point, edge_tolerance: f32) -> Option<String> {
    for cell in model.cells.iter().rev() {
        if !cell.is_drawable() || !cell.visible {
            continue;
        }
        match cell.kind {
            CellKind::Edge => {
                let pts = route_edge(model, cell);
                let tol = edge_tolerance.max(cell.style.stroke_width() * 0.5 + 3.0);
                if dist_point_to_polyline(p, &pts) <= tol {
                    return Some(cell.id.clone());
                }
            }
            CellKind::Vertex => {
                if let Some(rect) = cell_abs_rect(model, &cell.id) {
                    let local = unrotate_point(p, rect.center(), cell.style.rotation_deg());
                    if rect.expand(2.0).contains(local) {
                        return Some(cell.id.clone());
                    }
                }
            }
            _ => {}
        }
    }
    None
}

pub fn unrotate_point(p: Point, center: Point, deg: f32) -> Point {
    if deg.abs() < 0.01 {
        return p;
    }
    let rad = -deg.to_radians();
    let (s, c) = rad.sin_cos();
    let dx = p.x - center.x;
    let dy = p.y - center.y;
    Point::new(center.x + dx * c - dy * s, center.y + dx * s + dy * c)
}

pub fn rotate_point(p: Point, center: Point, deg: f32) -> Point {
    if deg.abs() < 0.01 {
        return p;
    }
    let rad = deg.to_radians();
    let (s, c) = rad.sin_cos();
    let dx = p.x - center.x;
    let dy = p.y - center.y;
    Point::new(center.x + dx * c - dy * s, center.y + dx * s + dy * c)
}
