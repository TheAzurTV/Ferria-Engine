//! Viewport: камера, ввод, гизмо по локальным осям, учёт блокировки.

use crate::gpu::{FerriaCallback, RenderData, Vertex2D, Vertex3D, VertexLine};
use crate::scene::{EntityKind, Scene};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2};
use eframe::egui_wgpu;
use ferria_core::{EngineSettings, ViewMode};
use glam::{EulerRot, Mat4, Quat, Vec3, Vec4};
use std::f32::consts::PI;
use std::sync::{Arc, Mutex};

const PX_PER_UNIT_2D: f32 = 80.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GizmoMode { Translate, Rotate, Scale }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GizmoPart {
    AxisX, AxisY, AxisZ,
    RingX, RingY, RingZ,
    ScaleX, ScaleY, ScaleZ,
}

pub struct Camera3D {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    pub fov_y_deg: f32,
}
impl Default for Camera3D {
    fn default() -> Self {
        Self { yaw: 0.7, pitch: 0.45, distance: 6.0, target: Vec3::new(0.0, 0.5, 0.0), fov_y_deg: 50.0 }
    }
}
impl Camera3D {
    pub fn eye(&self) -> Vec3 {
        let dir = Vec3::new(self.pitch.cos() * self.yaw.sin(), self.pitch.sin(), self.pitch.cos() * self.yaw.cos());
        self.target + dir * self.distance
    }
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let view = Mat4::look_at_rh(self.eye(), self.target, Vec3::Y);
        let proj = Mat4::perspective_rh(self.fov_y_deg.to_radians(), aspect, 0.05, 500.0);
        proj * view
    }
    pub fn basis(&self) -> (Vec3, Vec3) {
        let fwd = (self.target - self.eye()).normalize_or_zero();
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(fwd).normalize_or_zero();
        (right, up)
    }
}

pub struct ViewportState {
    pub cam: Camera3D,
    pub pan_2d: Vec2,
    pub zoom_2d: f32,
    pub drag_2d_entity: Option<u64>,
    pub drag_3d_entity: Option<u64>,
    pub wireframe: bool,
    pub unlit: bool,
    pub gizmo_mode: GizmoMode,
    pub active_gizmo: Option<GizmoPart>,
    pub hover_gizmo: Option<GizmoPart>,
    pub last_pointer_pos: Option<Pos2>,
}
impl Default for ViewportState {
    fn default() -> Self {
        Self {
            cam: Camera3D::default(),
            pan_2d: Vec2::ZERO,
            zoom_2d: 1.0,
            drag_2d_entity: None,
            drag_3d_entity: None,
            wireframe: false,
            unlit: false,
            gizmo_mode: GizmoMode::Translate,
            active_gizmo: None,
            hover_gizmo: None,
            last_pointer_pos: None,
        }
    }
}

fn is_locked(scene: &Scene, id: u64) -> bool {
    scene.entities.iter().find(|e| e.id == id).map(|e| e.locked).unwrap_or(false)
}

fn project(vp: Mat4, rect: Rect, p: Vec3) -> Option<Pos2> {
    let clip = vp * p.extend(1.0);
    if clip.w <= 0.01 { return None; }
    let ndc = clip.truncate() / clip.w;
    Some(Pos2::new(
        rect.center().x + ndc.x * rect.width() * 0.5,
        rect.center().y - ndc.y * rect.height() * 0.5,
    ))
}

fn world_to_screen_2d(w: Vec3, rect: Rect, state: &ViewportState) -> Pos2 {
    let k = state.zoom_2d * PX_PER_UNIT_2D;
    let center = rect.center() + state.pan_2d;
    Pos2::new(center.x + w.x * k, center.y - w.y * k)
}

fn ortho_2d(rect: Rect, state: &ViewportState) -> Mat4 {
    let hw = rect.width() * 0.5;
    let hh = rect.height() * 0.5;
    let k = state.zoom_2d * PX_PER_UNIT_2D;
    let sx = k / hw;
    let sy = k / hh;
    let tx = state.pan_2d.x / hw;
    let ty = -state.pan_2d.y / hh;
    Mat4::from_cols(
        Vec4::new(sx, 0.0, 0.0, 0.0),
        Vec4::new(0.0, sy, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 1.0, 0.0),
        Vec4::new(tx, ty, 0.0, 1.0),
    )
}

fn entity_in_mode(kind: EntityKind, mode: ViewMode) -> bool {
    match kind.dimension() {
        None => true,
        Some("2d") => mode == ViewMode::TwoD,
        Some("3d") => mode == ViewMode::ThreeD,
        _ => true,
    }
}

fn unit_cube() -> [Vec3; 8] {
    [
        Vec3::new(-0.5, -0.5, -0.5), Vec3::new(0.5, -0.5, -0.5),
        Vec3::new(0.5, 0.5, -0.5), Vec3::new(-0.5, 0.5, -0.5),
        Vec3::new(-0.5, -0.5, 0.5), Vec3::new(0.5, -0.5, 0.5),
        Vec3::new(0.5, 0.5, 0.5), Vec3::new(-0.5, 0.5, 0.5),
    ]
}

const CUBE_EDGES: [(usize, usize); 12] = [
    (0, 1), (1, 2), (2, 3), (3, 0),
    (4, 5), (5, 6), (6, 7), (7, 4),
    (0, 4), (1, 5), (2, 6), (3, 7),
];

fn dist_point_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let ap = p - a;
    let t = (ap.dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    let proj = a + ab * t;
    (p - proj).length()
}

fn ring_points(center: Vec3, axis: Vec3, radius: f32, segments: usize) -> Vec<Vec3> {
    let (u, v) = axis.any_orthonormal_pair();
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let a = i as f32 / segments as f32 * 2.0 * PI;
        pts.push(center + (u * a.cos() + v * a.sin()) * radius);
    }
    pts
}

fn local_axes_3d(scene: &Scene, id: u64) -> [Vec3; 3] {
    let world = scene.world_matrix(id);
    let (_, rot, _) = world.to_scale_rotation_translation();
    [rot * Vec3::X, rot * Vec3::Y, rot * Vec3::Z]
}

fn local_axes_2d(scene: &Scene, id: u64) -> [Vec3; 2] {
    let axes = local_axes_3d(scene, id);
    let x = Vec3::new(axes[0].x, axes[0].y, 0.0).normalize_or_zero();
    let y = Vec3::new(axes[1].x, axes[1].y, 0.0).normalize_or_zero();
    [if x.length() < 1e-6 { Vec3::X } else { x }, if y.length() < 1e-6 { Vec3::Y } else { y }]
}

fn pick_3d(scene: &Scene, vp: Mat4, rect: Rect, pos: Pos2) -> Option<u64> {
    let cube = unit_cube();
    let mut best: Option<(f32, u64)> = None;
    for e in &scene.entities {
        if !scene.is_effectively_visible(e.id) || !entity_in_mode(e.kind, ViewMode::ThreeD) || e.locked { continue; }
        let wp = scene.world_position(e.id);
        let Some(center_sp) = project(vp, rect, wp) else { continue; };
        let d_center = (center_sp - pos).length();
        let hit = match e.kind {
            EntityKind::Cube3D => {
                let world = scene.world_matrix(e.id);
                let mut min_x = f32::INFINITY; let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY; let mut max_y = f32::NEG_INFINITY;
                let mut ok = true;
                for c in cube {
                    let w = world.transform_point3(c);
                    if let Some(sp) = project(vp, rect, w) {
                        min_x = min_x.min(sp.x); min_y = min_y.min(sp.y);
                        max_x = max_x.max(sp.x); max_y = max_y.max(sp.y);
                    } else { ok = false; break; }
                }
                if ok && min_x <= max_x {
                    Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y)).expand(4.0).contains(pos)
                } else { d_center < 36.0 }
            }
            _ => d_center < 28.0,
        };
        if hit && best.map_or(true, |(bd, _)| d_center < bd) { best = Some((d_center, e.id)); }
    }
    best.map(|(_, id)| id)
}

fn hit_gizmo_3d(scene: &Scene, id: u64, mode: GizmoMode, vp: Mat4, rect: Rect, pos: Pos2) -> Option<GizmoPart> {
    if is_locked(scene, id) { return None; }
    let center_w = scene.world_position(id);
    let center_s = project(vp, rect, center_w)?;
    let axes = local_axes_3d(scene, id);
    let len = 1.5;
    let mut best: Option<(f32, GizmoPart)> = None;

    match mode {
        GizmoMode::Translate | GizmoMode::Scale => {
            for (i, axis) in axes.iter().enumerate() {
                let part = match (mode, i) {
                    (GizmoMode::Translate, 0) => GizmoPart::AxisX,
                    (GizmoMode::Translate, 1) => GizmoPart::AxisY,
                    (GizmoMode::Translate, _) => GizmoPart::AxisZ,
                    (GizmoMode::Scale, 0) => GizmoPart::ScaleX,
                    (GizmoMode::Scale, 1) => GizmoPart::ScaleY,
                    _ => GizmoPart::ScaleZ,
                };
                let end_w = center_w + *axis * len;
                let Some(end_s) = project(vp, rect, end_w) else { continue; };
                let d = dist_point_segment(pos, center_s, end_s);
                if d < 8.0 && best.map_or(true, |(bd, _)| d < bd) { best = Some((d, part)); }
            }
        }
        GizmoMode::Rotate => {
            for (i, axis) in axes.iter().enumerate() {
                let part = match i { 0 => GizmoPart::RingX, 1 => GizmoPart::RingY, _ => GizmoPart::RingZ };
                let ring = ring_points(center_w, *axis, len * 0.8, 32);
                let mut min_d = f32::INFINITY;
                for w in ring.windows(2) {
                    if let (Some(a), Some(b)) = (project(vp, rect, w[0]), project(vp, rect, w[1])) {
                        let d = dist_point_segment(pos, a, b);
                        if d < min_d { min_d = d; }
                    }
                }
                if min_d < 6.0 && best.map_or(true, |(bd, _)| min_d < bd) { best = Some((min_d, part)); }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn hit_gizmo_2d(scene: &Scene, id: u64, mode: GizmoMode, rect: Rect, state: &ViewportState, pos: Pos2) -> Option<GizmoPart> {
    if is_locked(scene, id) { return None; }
    let center_w = scene.world_position(id);
    let center_s = world_to_screen_2d(center_w, rect, state);
    let axes = local_axes_2d(scene, id);
    let len = 0.9;
    let mut best: Option<(f32, GizmoPart)> = None;

    match mode {
        GizmoMode::Translate | GizmoMode::Scale => {
            for (i, axis) in axes.iter().enumerate() {
                let part = match (mode, i) {
                    (GizmoMode::Translate, 0) => GizmoPart::AxisX,
                    (GizmoMode::Translate, _) => GizmoPart::AxisY,
                    (GizmoMode::Scale, 0) => GizmoPart::ScaleX,
                    _ => GizmoPart::ScaleY,
                };
                let end_s = world_to_screen_2d(center_w + *axis * len, rect, state);
                let d = dist_point_segment(pos, center_s, end_s);
                if d < 8.0 && best.map_or(true, |(bd, _)| d < bd) { best = Some((d, part)); }
            }
        }
        GizmoMode::Rotate => {
            let ring = ring_points(center_w, Vec3::Z, len * 0.8, 32);
            let mut min_d = f32::INFINITY;
            for w in ring.windows(2) {
                let a = world_to_screen_2d(w[0], rect, state);
                let b = world_to_screen_2d(w[1], rect, state);
                let d = dist_point_segment(pos, a, b);
                if d < min_d { min_d = d; }
            }
            if min_d < 6.0 { best = Some((min_d, GizmoPart::RingZ)); }
        }
    }
    best.map(|(_, p)| p)
}

fn gizmo_idx(part: GizmoPart) -> Option<usize> {
    match part {
        GizmoPart::AxisX | GizmoPart::RingX | GizmoPart::ScaleX => Some(0),
        GizmoPart::AxisY | GizmoPart::RingY | GizmoPart::ScaleY => Some(1),
        GizmoPart::AxisZ | GizmoPart::RingZ | GizmoPart::ScaleZ => Some(2),
    }
}

fn apply_gizmo_3d(
    scene: &mut Scene, id: u64, part: GizmoPart, mode: GizmoMode,
    vp: Mat4, rect: Rect, delta: Vec2, state: &mut ViewportState, cur_pos: Option<Pos2>,
) {
    if is_locked(scene, id) { return; }
    let Some(idx) = gizmo_idx(part) else { return; };
    let center_w = scene.world_position(id);
    let Some(center_s) = project(vp, rect, center_w) else { return; };
    let axes = local_axes_3d(scene, id);
    let world_axis = axes[idx];

    match mode {
        GizmoMode::Translate | GizmoMode::Scale => {
            let Some(end_s) = project(vp, rect, center_w + world_axis * 1.5) else { return; };
            let screen_dir = (end_s - center_s).normalized();
            let screen_amount = delta.dot(screen_dir);
            let fov = state.cam.fov_y_deg.to_radians();
            let world_h = 2.0 * state.cam.distance * (fov * 0.5).tan();
            let wpp = world_h / rect.height().max(1.0);
            let world_amount = screen_amount * wpp;

            if mode == GizmoMode::Translate {
                let local_delta = scene.world_delta_to_local(id, world_axis * world_amount);
                if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) {
                    e.transform.position[0] += local_delta.x;
                    e.transform.position[1] += local_delta.y;
                    e.transform.position[2] += local_delta.z;
                }
            } else if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) {
                e.transform.scale[idx] = (e.transform.scale[idx] * (1.0 + world_amount * 0.5)).clamp(0.05, 50.0);
            }
        }
        GizmoMode::Rotate => {
            let last = state.last_pointer_pos.unwrap_or(center_s);
            let cur = cur_pos.unwrap_or(center_s);
            let v1 = last - center_s;
            let v2 = cur - center_s;
            if v1.length() > 2.0 && v2.length() > 2.0 {
                let cross = v1.x * v2.y - v1.y * v2.x;
                let dot = v1.dot(v2);
                let angle = -cross.atan2(dot);

                let local_axis = match idx { 0 => Vec3::X, 1 => Vec3::Y, _ => Vec3::Z };
                if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) {
                    let ry = e.transform.rotation_deg[1].to_radians();
                    let rx = e.transform.rotation_deg[0].to_radians();
                    let rz = e.transform.rotation_deg[2].to_radians();
                    let q_cur = Quat::from_euler(EulerRot::YXZ, ry, rx, rz);
                    let q_delta = Quat::from_axis_angle(local_axis, angle);
                    let q_new = q_cur * q_delta;
                    let (ny, nx, nz) = q_new.to_euler(EulerRot::YXZ);
                    e.transform.rotation_deg = [nx.to_degrees(), ny.to_degrees(), nz.to_degrees()];
                }
            }
        }
    }
}

fn apply_gizmo_2d(
    scene: &mut Scene, id: u64, part: GizmoPart, mode: GizmoMode,
    rect: Rect, delta: Vec2, state: &mut ViewportState, cur_pos: Option<Pos2>,
) {
    if is_locked(scene, id) { return; }
    let Some(idx) = gizmo_idx(part) else { return; };
    let center_w = scene.world_position(id);
    let center_s = world_to_screen_2d(center_w, rect, state);
    let k = state.zoom_2d * PX_PER_UNIT_2D;
    let axes = local_axes_2d(scene, id);

    match mode {
        GizmoMode::Translate | GizmoMode::Scale => {
            if idx > 1 { return; }
            let world_axis = axes[idx];
            let end_s = world_to_screen_2d(center_w + world_axis * 0.9, rect, state);
            let screen_dir = (end_s - center_s).normalized();
            let screen_amount = delta.dot(screen_dir);
            let world_amount = screen_amount / k;
            if mode == GizmoMode::Translate {
                let local_delta = scene.world_delta_to_local(id, world_axis * world_amount);
                if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) {
                    e.transform.position[0] += local_delta.x;
                    e.transform.position[1] += local_delta.y;
                }
            } else if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) {
                e.transform.scale[idx] = (e.transform.scale[idx] * (1.0 + world_amount * 0.5)).clamp(0.05, 50.0);
            }
        }
        GizmoMode::Rotate => {
            let last = state.last_pointer_pos.unwrap_or(center_s);
            let cur = cur_pos.unwrap_or(center_s);
            let v1 = last - center_s;
            let v2 = cur - center_s;
            if v1.length() > 2.0 && v2.length() > 2.0 {
                let cross = v1.x * v2.y - v1.y * v2.x;
                let dot = v1.dot(v2);
                let angle = -cross.atan2(dot);
                if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) {
                    e.transform.rotation_deg[2] += angle.to_degrees();
                }
            }
        }
    }
}

fn draw_gizmo_3d(scene: &Scene, id: u64, state: &ViewportState, data: &mut RenderData) {
    if is_locked(scene, id) { return; }
    let center_w = scene.world_position(id);
    let axes = local_axes_3d(scene, id);
    let len = 1.5;
    let highlight = |part: GizmoPart| -> [f32; 3] {
        if state.active_gizmo == Some(part) || state.hover_gizmo == Some(part) {
            [1.0, 0.95, 0.2]
        } else {
            match part {
                GizmoPart::AxisX | GizmoPart::RingX | GizmoPart::ScaleX => [1.0, 0.25, 0.25],
                GizmoPart::AxisY | GizmoPart::RingY | GizmoPart::ScaleY => [0.25, 1.0, 0.25],
                GizmoPart::AxisZ | GizmoPart::RingZ | GizmoPart::ScaleZ => [0.25, 0.45, 1.0],
            }
        }
    };

    match state.gizmo_mode {
        GizmoMode::Translate | GizmoMode::Scale => {
            for (i, axis) in axes.iter().enumerate() {
                let part = match (state.gizmo_mode, i) {
                    (GizmoMode::Translate, 0) => GizmoPart::AxisX,
                    (GizmoMode::Translate, 1) => GizmoPart::AxisY,
                    (GizmoMode::Translate, _) => GizmoPart::AxisZ,
                    (GizmoMode::Scale, 0) => GizmoPart::ScaleX,
                    (GizmoMode::Scale, 1) => GizmoPart::ScaleY,
                    _ => GizmoPart::ScaleZ,
                };
                let col = highlight(part);
                let end = center_w + *axis * len;
                data.vertices_overlay.push(VertexLine { pos: center_w.to_array(), color: col });
                data.vertices_overlay.push(VertexLine { pos: end.to_array(), color: col });
                let (u, v) = axis.any_orthonormal_pair();
                if state.gizmo_mode == GizmoMode::Translate {
                    let back = end - *axis * 0.25;
                    let s = 0.12;
                    for dir in [u, -u, v, -v] {
                        data.vertices_overlay.push(VertexLine { pos: end.to_array(), color: col });
                        data.vertices_overlay.push(VertexLine { pos: (back + dir * s).to_array(), color: col });
                    }
                } else {
                    let s = 0.08;
                    let corners = [
                        end + u * s + v * s, end + u * s - v * s,
                        end - u * s - v * s, end - u * s + v * s,
                    ];
                    for j in 0..4 {
                        data.vertices_overlay.push(VertexLine { pos: corners[j].to_array(), color: col });
                        data.vertices_overlay.push(VertexLine { pos: corners[(j + 1) % 4].to_array(), color: col });
                    }
                }
            }
        }
        GizmoMode::Rotate => {
            for (i, axis) in axes.iter().enumerate() {
                let part = match i { 0 => GizmoPart::RingX, 1 => GizmoPart::RingY, _ => GizmoPart::RingZ };
                let col = highlight(part);
                let ring = ring_points(center_w, *axis, len * 0.8, 32);
                for w in ring.windows(2) {
                    data.vertices_overlay.push(VertexLine { pos: w[0].to_array(), color: col });
                    data.vertices_overlay.push(VertexLine { pos: w[1].to_array(), color: col });
                }
            }
        }
    }
}

fn draw_gizmo_2d(scene: &Scene, id: u64, state: &ViewportState, data: &mut RenderData) {
    if is_locked(scene, id) { return; }
    let center_w = scene.world_position(id);
    let axes = local_axes_2d(scene, id);
    let len = 0.9;
    let highlight = |part: GizmoPart| -> [f32; 3] {
        if state.active_gizmo == Some(part) || state.hover_gizmo == Some(part) {
            [1.0, 0.95, 0.2]
        } else {
            match part {
                GizmoPart::AxisX | GizmoPart::ScaleX => [1.0, 0.25, 0.25],
                GizmoPart::AxisY | GizmoPart::ScaleY => [0.25, 1.0, 0.25],
                GizmoPart::RingZ => [0.25, 0.45, 1.0],
                _ => [0.5, 0.5, 0.5],
            }
        }
    };

    match state.gizmo_mode {
        GizmoMode::Translate | GizmoMode::Scale => {
            for (i, axis) in axes.iter().enumerate() {
                let part = match (state.gizmo_mode, i) {
                    (GizmoMode::Translate, 0) => GizmoPart::AxisX,
                    (GizmoMode::Translate, _) => GizmoPart::AxisY,
                    (GizmoMode::Scale, 0) => GizmoPart::ScaleX,
                    _ => GizmoPart::ScaleY,
                };
                let col = highlight(part);
                let end = center_w + *axis * len;
                data.vertices_overlay.push(VertexLine { pos: [center_w.x, center_w.y, 0.0], color: col });
                data.vertices_overlay.push(VertexLine { pos: [end.x, end.y, 0.0], color: col });
                let perp = Vec3::new(-axis.y, axis.x, 0.0);
                if state.gizmo_mode == GizmoMode::Translate {
                    let back = end - *axis * 0.15;
                    let s = 0.08;
                    for dir in [perp, -perp] {
                        data.vertices_overlay.push(VertexLine { pos: [end.x, end.y, 0.0], color: col });
                        data.vertices_overlay.push(VertexLine { pos: [(back + dir * s).x, (back + dir * s).y, 0.0], color: col });
                    }
                } else {
                    let s = 0.06;
                    let corners = [
                        end + perp * s + *axis * s, end - perp * s + *axis * s,
                        end - perp * s - *axis * s, end + perp * s - *axis * s,
                    ];
                    for j in 0..4 {
                        data.vertices_overlay.push(VertexLine { pos: [corners[j].x, corners[j].y, 0.0], color: col });
                        data.vertices_overlay.push(VertexLine { pos: [corners[(j + 1) % 4].x, corners[(j + 1) % 4].y, 0.0], color: col });
                    }
                }
            }
        }
        GizmoMode::Rotate => {
            let col = highlight(GizmoPart::RingZ);
            let ring = ring_points(center_w, Vec3::Z, len * 0.8, 32);
            for w in ring.windows(2) {
                data.vertices_overlay.push(VertexLine { pos: [w[0].x, w[0].y, 0.0], color: col });
                data.vertices_overlay.push(VertexLine { pos: [w[1].x, w[1].y, 0.0], color: col });
            }
        }
    }
}

pub fn render_viewport(
    ui: &mut egui::Ui,
    scene: &mut Scene,
    state: &mut ViewportState,
    view_mode: ViewMode,
    settings: &mut EngineSettings,
    gpu_data: &Arc<Mutex<RenderData>>,
    target_format: wgpu::TextureFormat,
) {
    state.cam.fov_y_deg = settings.camera_fov;
    let sens = settings.camera_sensitivity.clamp(0.2, 4.0);


    ui.horizontal(|ui| {
        ui.strong(match view_mode { ViewMode::TwoD => "2D Viewport", ViewMode::ThreeD => "3D Viewport" });
        ui.separator();
        if ui.button("Сброс камеры").clicked() {
            state.cam = Camera3D::default();
            state.pan_2d = Vec2::ZERO;
            state.zoom_2d = 1.0;
        }
        ui.separator();
        let solid = !state.wireframe && !state.unlit;
        if ui.selectable_label(solid, "Сплошной").clicked() { state.wireframe = false; state.unlit = false; }
        if ui.selectable_label(state.wireframe, "Каркас").clicked() { state.wireframe = true; state.unlit = false; }
        if ui.selectable_label(state.unlit, "Без света").clicked() { state.unlit = true; state.wireframe = false; }
        ui.toggle_value(&mut settings.show_grid, "Сетка");
        ui.toggle_value(&mut settings.show_axes, "Оси");
        ui.separator();
        if ui.selectable_label(state.gizmo_mode == GizmoMode::Translate, "Move (W)").clicked() { state.gizmo_mode = GizmoMode::Translate; }
        if ui.selectable_label(state.gizmo_mode == GizmoMode::Rotate, "Rotate (E)").clicked() { state.gizmo_mode = GizmoMode::Rotate; }
        if ui.selectable_label(state.gizmo_mode == GizmoMode::Scale, "Scale (R)").clicked() { state.gizmo_mode = GizmoMode::Scale; }
    });
    ui.add_space(4.0);

    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let rect = response.rect;
    let dark = ui.visuals().dark_mode;
    let bg = if dark { Color32::from_rgb(22, 24, 28) } else { Color32::from_rgb(236, 239, 244) };
    painter.rect_filled(rect, 0.0_f32, bg);

    let shift = ui.input(|i| i.modifiers.shift);
    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
    if response.hovered() && scroll.abs() > 0.01 {
        let f = (scroll * 0.0012 * sens).clamp(-0.2, 0.2).exp();
        match view_mode {
            ViewMode::ThreeD => state.cam.distance = (state.cam.distance / f).clamp(1.2, 80.0),
            ViewMode::TwoD => state.zoom_2d = (state.zoom_2d * f).clamp(0.15, 10.0),
        }
    }

    let mut delta = response.drag_delta();
    delta.x = delta.x.clamp(-200.0, 200.0);
    delta.y = delta.y.clamp(-200.0, 200.0);

    let aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
    let vp = state.cam.view_proj(aspect);
    let mut data = RenderData::default();

    let sel_locked = scene.selected_id.map(|id| is_locked(scene, id)).unwrap_or(false);

    match view_mode {
        ViewMode::ThreeD => {
            if response.dragged_by(egui::PointerButton::Secondary) && !shift {
                state.cam.yaw -= delta.x * 0.006 * sens;
                state.cam.pitch = (state.cam.pitch + delta.y * 0.006 * sens).clamp(-1.4, 1.4);
            } else if response.dragged_by(egui::PointerButton::Middle)
                || (response.dragged_by(egui::PointerButton::Secondary) && shift)
            {
                let (right, up) = state.cam.basis();
                let speed = state.cam.distance * 0.0015 * sens;
                state.cam.target -= right * (delta.x * speed);
                state.cam.target += up * (delta.y * speed);
            }

            if !sel_locked {
                if let Some(sel) = scene.selected_id {
                    state.hover_gizmo = response.hover_pos()
                        .and_then(|p| hit_gizmo_3d(scene, sel, state.gizmo_mode, vp, rect, p));
                } else { state.hover_gizmo = None; }
            } else { state.hover_gizmo = None; }

            if response.drag_started_by(egui::PointerButton::Primary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    let mut handled = false;
                    if !sel_locked {
                        if let Some(sel) = scene.selected_id {
                            if let Some(part) = hit_gizmo_3d(scene, sel, state.gizmo_mode, vp, rect, pos) {
                                state.active_gizmo = Some(part);
                                state.drag_3d_entity = None;
                                state.last_pointer_pos = Some(pos);
                                handled = true;
                            }
                        }
                    }
                    if !handled {
                        if let Some(id) = pick_3d(scene, vp, rect, pos) {
                            scene.selected_id = Some(id);
                            state.drag_3d_entity = Some(id);
                            state.active_gizmo = None;
                        } else {
                            state.drag_3d_entity = None;
                            state.active_gizmo = None;
                        }
                    }
                }
            }
            if response.dragged_by(egui::PointerButton::Primary) {
                let cur_pos = response.interact_pointer_pos();
                if let Some(part) = state.active_gizmo {
                    if let Some(sel) = scene.selected_id {
                        apply_gizmo_3d(scene, sel, part, state.gizmo_mode, vp, rect, delta, state, cur_pos);
                    }
                    state.last_pointer_pos = cur_pos;
                } else if let Some(id) = state.drag_3d_entity {
                    if !is_locked(scene, id) {
                        let fov = state.cam.fov_y_deg.to_radians();
                        let world_h = 2.0 * state.cam.distance * (fov * 0.5).tan();
                        let wpp = world_h / rect.height().max(1.0);
                        let (right, up) = state.cam.basis();
                        let world_delta = right * (delta.x * wpp) + up * (-delta.y * wpp);
                        let local_delta = scene.world_delta_to_local(id, world_delta);
                        if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) {
                            e.transform.position[0] += local_delta.x;
                            e.transform.position[1] += local_delta.y;
                            e.transform.position[2] += local_delta.z;
                        }
                    }
                }
            }
            if response.drag_stopped() {
                state.drag_3d_entity = None;
                state.active_gizmo = None;
                state.last_pointer_pos = None;
            }
            if response.clicked_by(egui::PointerButton::Primary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    let over_gizmo = !sel_locked && scene.selected_id
                        .and_then(|sel| hit_gizmo_3d(scene, sel, state.gizmo_mode, vp, rect, pos))
                        .is_some();
                    if !over_gizmo {
                        scene.selected_id = pick_3d(scene, vp, rect, pos);
                    }
                }
            }

            data.uniforms.view_proj = vp.to_cols_array_2d();
            data.uniforms.light_dir = [0.45, 0.85, 0.3];
            data.uniforms.unlit = if state.unlit { 1.0 } else { 0.0 };

            if settings.show_grid {
                let n = settings.grid_extent as i32;
                let ext = n as f32;
                let gcol = [0.34, 0.38, 0.44];
                let mcol = [0.5, 0.55, 0.62];
                for i in -n..=n {
                    let v = i as f32;
                    let col = if i == 0 { mcol } else { gcol };
                    data.vertices_lines.push(VertexLine { pos: [v, 0.0, -ext], color: col });
                    data.vertices_lines.push(VertexLine { pos: [v, 0.0, ext], color: col });
                    data.vertices_lines.push(VertexLine { pos: [-ext, 0.0, v], color: col });
                    data.vertices_lines.push(VertexLine { pos: [ext, 0.0, v], color: col });
                }
            }
            if settings.show_axes {
                let axes = [
                    ([2.5, 0.0, 0.0], [0.9, 0.33, 0.33]),
                    ([0.0, 2.5, 0.0], [0.37, 0.78, 0.41]),
                    ([0.0, 0.0, 2.5], [0.29, 0.57, 0.92]),
                ];
                for (p, col) in axes {
                    data.vertices_lines.push(VertexLine { pos: [0.0, 0.0, 0.0], color: col });
                    data.vertices_lines.push(VertexLine { pos: p, color: col });
                }
            }

            let unit = unit_cube();
            let faces_def = [
                ([0, 1, 2, 3], Vec3::new(0.0, 0.0, -1.0)),
                ([4, 5, 6, 7], Vec3::new(0.0, 0.0, 1.0)),
                ([0, 1, 5, 4], Vec3::new(0.0, -1.0, 0.0)),
                ([2, 3, 7, 6], Vec3::new(0.0, 1.0, 0.0)),
                ([1, 2, 6, 5], Vec3::new(1.0, 0.0, 0.0)),
                ([3, 0, 4, 7], Vec3::new(-1.0, 0.0, 0.0)),
            ];
            struct Face { depth: f32, pts: [Vec3; 4], normal: Vec3, color: [f32; 3] }
            let mut all_faces: Vec<Face> = Vec::new();

            for e in &scene.entities {
                if !scene.is_effectively_visible(e.id) || !entity_in_mode(e.kind, view_mode) { continue; }
                let selected = scene.selected_id == Some(e.id);
                match e.kind {
                    EntityKind::Cube3D => {
                        let world = scene.world_matrix(e.id);
                        let verts: [Vec3; 8] = unit.map(|v| world.transform_point3(v));
                        let color = [
                            e.color[0] as f32 / 255.0,
                            e.color[1] as f32 / 255.0,
                            e.color[2] as f32 / 255.0,
                        ];
                        if state.wireframe {
                            let line_col = if selected { [1.0, 1.0, 1.0] } else { color };
                            for (a, b) in CUBE_EDGES {
                                data.vertices_overlay.push(VertexLine { pos: verts[a].to_array(), color: line_col });
                                data.vertices_overlay.push(VertexLine { pos: verts[b].to_array(), color: line_col });
                            }
                        } else {
                            for (idx, n_local) in faces_def {
                                let pts = [verts[idx[0]], verts[idx[1]], verts[idx[2]], verts[idx[3]]];
                                let center = (pts[0] + pts[1] + pts[2] + pts[3]) / 4.0;
                                let depth = (vp * center.extend(1.0)).w;
                                let normal = world.transform_vector3(n_local).normalize_or_zero();
                                all_faces.push(Face { depth, pts, normal, color });
                            }
                            if selected {
                                for (a, b) in CUBE_EDGES {
                                    data.vertices_overlay.push(VertexLine { pos: verts[a].to_array(), color: [1.0, 1.0, 1.0] });
                                    data.vertices_overlay.push(VertexLine { pos: verts[b].to_array(), color: [1.0, 1.0, 1.0] });
                                }
                            }
                        }
                    }
                    EntityKind::Camera | EntityKind::Light => {
                        let p = scene.world_position(e.id);
                        let col = if e.kind == EntityKind::Camera { [0.43, 0.67, 1.0] } else { [1.0, 0.92, 0.51] };
                        let s = 0.25;
                        data.vertices_lines.push(VertexLine { pos: [p.x - s, p.y, p.z], color: col });
                        data.vertices_lines.push(VertexLine { pos: [p.x + s, p.y, p.z], color: col });
                        data.vertices_lines.push(VertexLine { pos: [p.x, p.y - s, p.z], color: col });
                        data.vertices_lines.push(VertexLine { pos: [p.x, p.y + s, p.z], color: col });
                        data.vertices_lines.push(VertexLine { pos: [p.x, p.y, p.z - s], color: col });
                        data.vertices_lines.push(VertexLine { pos: [p.x, p.y, p.z + s], color: col });
                    }
                    EntityKind::Sprite2D => {}
                }
            }

            all_faces.sort_by(|a, b| b.depth.partial_cmp(&a.depth).unwrap_or(std::cmp::Ordering::Equal));
            for f in all_faces {
                let p = f.pts;
                let n = f.normal.to_array();
                let col = f.color;
                let tri = |a: Vec3, b: Vec3, c: Vec3| [
                    Vertex3D { pos: a.to_array(), normal: n, color: col },
                    Vertex3D { pos: b.to_array(), normal: n, color: col },
                    Vertex3D { pos: c.to_array(), normal: n, color: col },
                ];
                data.vertices_3d.extend_from_slice(&tri(p[0], p[1], p[2]));
                data.vertices_3d.extend_from_slice(&tri(p[0], p[2], p[3]));
            }

            if let Some(sel) = scene.selected_id {
                if !is_locked(scene, sel) {
                    draw_gizmo_3d(scene, sel, state, &mut data);
                }
            }
        }
        ViewMode::TwoD => {
            let k = state.zoom_2d * PX_PER_UNIT_2D;
            let center = rect.center() + state.pan_2d;

            if response.dragged_by(egui::PointerButton::Middle)
                || response.dragged_by(egui::PointerButton::Secondary)
            {
                state.pan_2d += delta;
            }

            let hit_test = |pos: Pos2, scene: &Scene| -> Option<u64> {
                let wx = (pos.x - center.x) / k;
                let wy = -(pos.y - center.y) / k;
                let world_p = Vec3::new(wx, wy, 0.0);
                let mut best: Option<(f32, u64)> = None;
                for e in scene.entities.iter().rev() {
                    if !scene.is_effectively_visible(e.id) || !entity_in_mode(e.kind, view_mode) || e.locked { continue; }
                    let world = scene.world_matrix(e.id);
                    let local_p = world.inverse().transform_point3(world_p);
                    let hit = match e.kind {
                        EntityKind::Sprite2D => local_p.x.abs() <= 0.5 && local_p.y.abs() <= 0.5,
                        _ => {
                            let wp = scene.world_position(e.id);
                            let sp = Pos2::new(center.x + wp.x * k, center.y - wp.y * k);
                            (pos - sp).length() <= 18.0
                        }
                    };
                    if hit {
                        let wp = scene.world_position(e.id);
                        let sp = Pos2::new(center.x + wp.x * k, center.y - wp.y * k);
                        let d = (pos - sp).length();
                        if best.map_or(true, |(bd, _)| d < bd) { best = Some((d, e.id)); }
                    }
                }
                best.map(|(_, id)| id)
            };

            if !sel_locked {
                if let Some(sel) = scene.selected_id {
                    state.hover_gizmo = response.hover_pos()
                        .and_then(|p| hit_gizmo_2d(scene, sel, state.gizmo_mode, rect, state, p));
                } else { state.hover_gizmo = None; }
            } else { state.hover_gizmo = None; }

            if response.drag_started_by(egui::PointerButton::Primary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    let mut handled = false;
                    if !sel_locked {
                        if let Some(sel) = scene.selected_id {
                            if let Some(part) = hit_gizmo_2d(scene, sel, state.gizmo_mode, rect, state, pos) {
                                state.active_gizmo = Some(part);
                                state.drag_2d_entity = None;
                                state.last_pointer_pos = Some(pos);
                                handled = true;
                            }
                        }
                    }
                    if !handled {
                        if let Some(id) = hit_test(pos, scene) {
                            scene.selected_id = Some(id);
                            state.drag_2d_entity = Some(id);
                            state.active_gizmo = None;
                        } else {
                            state.drag_2d_entity = None;
                            state.active_gizmo = None;
                        }
                    }
                }
            }
            if response.dragged_by(egui::PointerButton::Primary) {
                let cur_pos = response.interact_pointer_pos();
                if let Some(part) = state.active_gizmo {
                    if let Some(sel) = scene.selected_id {
                        apply_gizmo_2d(scene, sel, part, state.gizmo_mode, rect, delta, state, cur_pos);
                    }
                    state.last_pointer_pos = cur_pos;
                } else if let Some(id) = state.drag_2d_entity {
                    if !is_locked(scene, id) {
                        let world_delta = Vec3::new(delta.x / k, -delta.y / k, 0.0);
                        let local_delta = scene.world_delta_to_local(id, world_delta);
                        if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) {
                            e.transform.position[0] += local_delta.x;
                            e.transform.position[1] += local_delta.y;
                        }
                    }
                }
            }
            if response.drag_stopped() {
                state.drag_2d_entity = None;
                state.active_gizmo = None;
                state.last_pointer_pos = None;
            }
            if response.clicked_by(egui::PointerButton::Primary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    let over_gizmo = !sel_locked && scene.selected_id
                        .and_then(|sel| hit_gizmo_2d(scene, sel, state.gizmo_mode, rect, state, pos))
                        .is_some();
                    if !over_gizmo {
                        scene.selected_id = hit_test(pos, scene);
                    }
                }
            }

            let vp2 = ortho_2d(rect, state);
            data.uniforms.view_proj = vp2.to_cols_array_2d();
            data.uniforms.unlit = 1.0;

            if settings.show_grid || settings.show_axes {
                let half_w = (rect.width() * 0.5) / k;
                let half_h = (rect.height() * 0.5) / k;
                let cx = -state.pan_2d.x / k;
                let cy = state.pan_2d.y / k;
                let x0 = ((cx - half_w).floor() as i32 - 1).max(-500);
                let x1 = ((cx + half_w).ceil() as i32 + 1).min(500);
                let y0 = ((cy - half_h).floor() as i32 - 1).max(-500);
                let y1 = ((cy + half_h).ceil() as i32 + 1).min(500);
                let grid_col = [0.28, 0.32, 0.38];
                let x_axis_col = [0.85, 0.3, 0.3];
                let y_axis_col = [0.3, 0.75, 0.35];
                if settings.show_grid {
                    for ix in x0..=x1 {
                        if ix == 0 && settings.show_axes { continue; }
                        data.vertices_lines.push(VertexLine { pos: [ix as f32, y0 as f32, 0.0], color: grid_col });
                        data.vertices_lines.push(VertexLine { pos: [ix as f32, y1 as f32, 0.0], color: grid_col });
                    }
                    for iy in y0..=y1 {
                        if iy == 0 && settings.show_axes { continue; }
                        data.vertices_lines.push(VertexLine { pos: [x0 as f32, iy as f32, 0.0], color: grid_col });
                        data.vertices_lines.push(VertexLine { pos: [x1 as f32, iy as f32, 0.0], color: grid_col });
                    }
                }
                if settings.show_axes {
                    data.vertices_lines.push(VertexLine { pos: [x0 as f32, 0.0, 0.0], color: x_axis_col });
                    data.vertices_lines.push(VertexLine { pos: [x1 as f32, 0.0, 0.0], color: x_axis_col });
                    data.vertices_lines.push(VertexLine { pos: [0.0, y0 as f32, 0.0], color: y_axis_col });
                    data.vertices_lines.push(VertexLine { pos: [0.0, y1 as f32, 0.0], color: y_axis_col });
                }
            }

            let corners = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
            for e in &scene.entities {
                if !scene.is_effectively_visible(e.id) || !entity_in_mode(e.kind, view_mode) { continue; }
                let selected = scene.selected_id == Some(e.id);
                match e.kind {
                    EntityKind::Sprite2D => {
                        let world = scene.world_matrix(e.id);
                        let pts: [[f32; 2]; 4] = [
                            world_xy(world, corners[0]), world_xy(world, corners[1]),
                            world_xy(world, corners[2]), world_xy(world, corners[3]),
                        ];
                        let base_col = [
                            e.color[0] as f32 / 255.0,
                            e.color[1] as f32 / 255.0,
                            e.color[2] as f32 / 255.0,
                        ];
                        if state.wireframe {
                            let line_col = if selected { [1.0, 1.0, 1.0] } else { base_col };
                            for i in 0..4 {
                                let a = pts[i]; let b = pts[(i + 1) % 4];
                                data.vertices_overlay.push(VertexLine { pos: [a[0], a[1], 0.0], color: line_col });
                                data.vertices_overlay.push(VertexLine { pos: [b[0], b[1], 0.0], color: line_col });
                            }
                        } else {
                            let col = [base_col[0], base_col[1], base_col[2], 1.0];
                            let tri = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| [
                                Vertex2D { pos: a, color: col },
                                Vertex2D { pos: b, color: col },
                                Vertex2D { pos: c, color: col },
                            ];
                            data.vertices_2d.extend_from_slice(&tri(pts[0], pts[1], pts[2]));
                            data.vertices_2d.extend_from_slice(&tri(pts[0], pts[2], pts[3]));
                            if selected {
                                for i in 0..4 {
                                    let a = pts[i]; let b = pts[(i + 1) % 4];
                                    data.vertices_overlay.push(VertexLine { pos: [a[0], a[1], 0.0], color: [1.0, 1.0, 1.0] });
                                    data.vertices_overlay.push(VertexLine { pos: [b[0], b[1], 0.0], color: [1.0, 1.0, 1.0] });
                                }
                            }
                        }
                    }
                    EntityKind::Camera | EntityKind::Light => {
                        let p = scene.world_position(e.id);
                        let col = if e.kind == EntityKind::Camera { [0.43, 0.67, 1.0] } else { [1.0, 0.92, 0.51] };
                        let s = 0.3;
                        data.vertices_overlay.push(VertexLine { pos: [p.x - s, p.y, 0.0], color: col });
                        data.vertices_overlay.push(VertexLine { pos: [p.x + s, p.y, 0.0], color: col });
                        data.vertices_overlay.push(VertexLine { pos: [p.x, p.y - s, 0.0], color: col });
                        data.vertices_overlay.push(VertexLine { pos: [p.x, p.y + s, 0.0], color: col });
                    }
                    EntityKind::Cube3D => {}
                }
            }

            if let Some(sel) = scene.selected_id {
                if !is_locked(scene, sel) {
                    draw_gizmo_2d(scene, sel, state, &mut data);
                }
            }
        }
    }

    *gpu_data.lock().unwrap() = data;
    painter.add(egui_wgpu::Callback::new_paint_callback(
        rect,
        FerriaCallback { data: gpu_data.clone(), target_format },
    ));

    draw_axis_corner(&painter, rect, state, view_mode);
}

fn draw_axis_corner(painter: &egui::Painter, rect: Rect, state: &ViewportState, view_mode: ViewMode) {
    let origin = Pos2::new(rect.right() - 60.0, rect.top() + 60.0);
    let len = 30.0_f32;
    match view_mode {
        ViewMode::ThreeD => {
            let view = Mat4::look_at_rh(state.cam.eye(), state.cam.target, Vec3::Y);
            for (v, col, name) in [
                (Vec3::X, Color32::from_rgb(235, 85, 85), "X"),
                (Vec3::Y, Color32::from_rgb(95, 205, 105), "Y"),
                (Vec3::Z, Color32::from_rgb(75, 145, 235), "Z"),
            ] {
                let vs = view.transform_vector3(v);
                let end = origin + Vec2::new(vs.x, -vs.y) * len;
                painter.line_segment([origin, end], egui::Stroke::new(2.0_f32, col));
                painter.text(end, egui::Align2::CENTER_CENTER, name, egui::FontId::monospace(11.0_f32), col);
            }
        }
        ViewMode::TwoD => {
            painter.line_segment([origin, origin + Vec2::new(len, 0.0)], egui::Stroke::new(2.0_f32, Color32::from_rgb(235, 85, 85)));
            painter.text(origin + Vec2::new(len + 6.0, 0.0), egui::Align2::LEFT_CENTER, "X", egui::FontId::monospace(11.0_f32), Color32::from_rgb(235, 85, 85));
            painter.line_segment([origin, origin + Vec2::new(0.0, -len)], egui::Stroke::new(2.0_f32, Color32::from_rgb(95, 205, 105)));
            painter.text(origin + Vec2::new(0.0, -len - 6.0), egui::Align2::CENTER_BOTTOM, "Y", egui::FontId::monospace(11.0_f32), Color32::from_rgb(95, 205, 105));
        }
    }
}

fn world_xy(world: Mat4, corner: (f32, f32)) -> [f32; 2] {
    let p = world.transform_point3(Vec3::new(corner.0, corner.1, 0.0));
    [p.x, p.y]
}

