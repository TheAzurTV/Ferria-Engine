//! Сцена (Scene Graph): трансформации, иерархия, снимки для Undo, копирование.

use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntityKind { Cube3D, Sprite2D, Camera, Light }

impl EntityKind {
    pub fn label(&self) -> &'static str {
        match self {
            EntityKind::Cube3D => "3D Куб",
            EntityKind::Sprite2D => "2D Спрайт",
            EntityKind::Camera => "Камера",
            EntityKind::Light => "Свет",
        }
    }
    pub fn badge(&self) -> &'static str {
        match self {
            EntityKind::Cube3D => "3D",
            EntityKind::Sprite2D => "2D",
            EntityKind::Camera => "CAM",
            EntityKind::Light => "LGT",
        }
    }
    pub fn dimension(&self) -> Option<&'static str> {
        match self {
            EntityKind::Sprite2D => Some("2d"),
            EntityKind::Cube3D | EntityKind::Light => Some("3d"),
            EntityKind::Camera => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transform {
    pub position: [f32; 3],
    pub rotation_deg: [f32; 3],
    pub scale: [f32; 3],
}
impl Default for Transform {
    fn default() -> Self {
        Self { position: [0.0; 3], rotation_deg: [0.0; 3], scale: [1.0; 3] }
    }
}
impl Transform {
    pub fn local_matrix(&self) -> Mat4 {
        let t = Vec3::from_array(self.position);
        let s = Vec3::from_array(self.scale);
        let r = Quat::from_euler(
            EulerRot::YXZ,
            self.rotation_deg[1].to_radians(),
            self.rotation_deg[0].to_radians(),
            self.rotation_deg[2].to_radians(),
        );
        Mat4::from_scale_rotation_translation(s, r, t)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    pub id: u64,
    pub name: String,
    pub kind: EntityKind,
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    pub color: [u8; 3],
    pub transform: Transform,
    pub parent: Option<u64>,
}

#[derive(Serialize, Deserialize)]
struct SceneFile {
    #[serde(default = "default_version")] version: u32,
    #[serde(default = "default_dimension")] dimension: String,
    #[serde(default = "default_next_id")] next_id: u64,
    #[serde(default)] selected_id: Option<u64>,
    #[serde(default)] entities: Vec<Entity>,
}
fn default_version() -> u32 { 1 }
fn default_dimension() -> String { "3d".into() }
fn default_next_id() -> u64 { 1 }

#[derive(Clone)]
pub struct Scene {
    pub entities: Vec<Entity>,
    pub selected_id: Option<u64>,
    pub collapsed: HashSet<u64>,
    pub dimension: String,
    next_id: u64,
}

impl Scene {
    pub fn new(dimension: &str) -> Self {
        let mut scene = Self {
            entities: Vec::new(),
            selected_id: None,
            collapsed: HashSet::new(),
            dimension: dimension.to_string(),
            next_id: 1,
        };

        if dimension == "2d" {
            scene.push_entity("MainCamera", EntityKind::Camera, [0.0, 0.0, 0.0], [102, 140, 242]);
            let player = scene.push_entity("Player", EntityKind::Sprite2D, [0.0, 0.0, 0.0], [242, 158, 56]);
            scene.set_scale(player, [1.5, 1.5, 1.0]);
            let weapon = scene.push_child(player, "Weapon", EntityKind::Sprite2D, [1.0, 0.15, 0.0], [90, 150, 230]);
            scene.set_scale(weapon, [0.8, 0.35, 1.0]);
            let muzzle = scene.push_child(weapon, "Muzzle", EntityKind::Sprite2D, [0.7, 0.0, 0.0], [255, 225, 90]);
            scene.set_scale(muzzle, [0.3, 0.3, 1.0]);
            scene.push_entity("Enemy", EntityKind::Sprite2D, [2.5, 0.8, 0.0], [82, 199, 148]);
            scene.selected_id = Some(player);
        } else {
            scene.push_entity("MainCamera", EntityKind::Camera, [0.0, 2.2, 7.0], [102, 140, 242]);
            scene.push_entity("DirectionalLight", EntityKind::Light, [3.0, 5.0, 2.0], [255, 235, 153]);
            let player = scene.push_entity("Player", EntityKind::Cube3D, [0.0, 0.5, 0.0], [242, 158, 56]);
            let weapon = scene.push_child(player, "Weapon", EntityKind::Cube3D, [0.7, 0.25, 0.2], [90, 150, 230]);
            scene.set_scale(weapon, [0.4, 0.25, 0.8]);
            let muzzle = scene.push_child(weapon, "Muzzle", EntityKind::Cube3D, [0.0, 0.0, 0.65], [255, 225, 90]);
            scene.set_scale(muzzle, [0.2, 0.2, 0.2]);
            scene.selected_id = Some(player);
        }
        scene
    }

    pub fn push_entity(&mut self, name: &str, kind: EntityKind, pos: [f32; 3], color: [u8; 3]) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let mut t = Transform::default();
        t.position = pos;
        self.entities.push(Entity {
            id, name: name.to_string(), kind, visible: true, locked: false, color,
            transform: t, parent: None,
        });
        id
    }

    pub fn push_child(&mut self, parent: u64, name: &str, kind: EntityKind, local_pos: [f32; 3], color: [u8; 3]) -> u64 {
        let id = self.push_entity(name, kind, local_pos, color);
        if let Some(e) = self.entities.iter_mut().find(|e| e.id == id) { e.parent = Some(parent); }
        id
    }

    fn set_scale(&mut self, id: u64, scale: [f32; 3]) {
        if let Some(e) = self.entities.iter_mut().find(|e| e.id == id) { e.transform.scale = scale; }
    }

    pub fn add(&mut self, kind: EntityKind, world_pos: [f32; 3], parent: Option<u64>) -> u64 {
        let id = self.next_id;
        let name = format!("{}_{}", kind.label().replace(' ', "_"), id);
        let color = match kind {
            EntityKind::Cube3D => [217, 140, 64],
            EntityKind::Sprite2D => [77, 191, 140],
            EntityKind::Camera => [102, 140, 242],
            EntityKind::Light => [255, 235, 153],
        };
        let local_pos = if let Some(pid) = parent {
            let parent_world = self.world_matrix(pid);
            parent_world.inverse().transform_point3(Vec3::from_array(world_pos)).to_array()
        } else { world_pos };
        let id = self.push_entity(&name, kind, local_pos, color);
        if let Some(pid) = parent {
            if let Some(e) = self.entities.iter_mut().find(|e| e.id == id) { e.parent = Some(pid); }
        }
        self.selected_id = Some(id);
        id
    }

    pub fn children_of(&self, parent: Option<u64>) -> Vec<u64> {
        self.entities.iter().filter(|e| e.parent == parent).map(|e| e.id).collect()
    }

    pub fn has_children(&self, id: u64) -> bool {
        self.entities.iter().any(|e| e.parent == Some(id))
    }

    pub fn parent_world_matrix(&self, id: u64) -> Mat4 {
        let Some(entity) = self.entities.iter().find(|e| e.id == id) else { return Mat4::IDENTITY; };
        let mut chain = Vec::new();
        let mut cur = entity.parent;
        let mut guard = 0;
        while let Some(pid) = cur {
            guard += 1;
            if guard > 128 { break; }
            if let Some(p) = self.entities.iter().find(|e| e.id == pid) {
                chain.push(pid);
                cur = p.parent;
            } else { break; }
        }
        let mut m = Mat4::IDENTITY;
        for pid in chain.into_iter().rev() {
            if let Some(p) = self.entities.iter().find(|e| e.id == pid) {
                m *= p.transform.local_matrix();
            }
        }
        m
    }

    pub fn world_matrix(&self, id: u64) -> Mat4 {
        let Some(e) = self.entities.iter().find(|e| e.id == id) else { return Mat4::IDENTITY; };
        self.parent_world_matrix(id) * e.transform.local_matrix()
    }

    pub fn world_position(&self, id: u64) -> Vec3 {
        self.world_matrix(id).col(3).truncate()
    }

    pub fn world_delta_to_local(&self, id: u64, world_delta: Vec3) -> Vec3 {
        self.parent_world_matrix(id).inverse().transform_vector3(world_delta)
    }

    pub fn is_effectively_visible(&self, id: u64) -> bool {
        let Some(e) = self.entities.iter().find(|e| e.id == id) else { return false; };
        if !e.visible { return false; }
        let mut cur = e.parent;
        let mut guard = 0;
        while let Some(pid) = cur {
            guard += 1;
            if guard > 128 { break; }
            if let Some(p) = self.entities.iter().find(|e| e.id == pid) {
                if !p.visible { return false; }
                cur = p.parent;
            } else { break; }
        }
        true
    }

    pub fn hidden_by_parent(&self, id: u64) -> Option<u64> {
        let e = self.entities.iter().find(|e| e.id == id)?;
        let mut cur = e.parent;
        let mut guard = 0;
        while let Some(pid) = cur {
            guard += 1;
            if guard > 128 { break; }
            if let Some(p) = self.entities.iter().find(|e| e.id == pid) {
                if !p.visible { return Some(pid); }
                cur = p.parent;
            } else { break; }
        }
        None
    }

    pub fn is_descendant_of(&self, candidate: u64, ancestor: u64) -> bool {
        let mut cur = Some(candidate);
        let mut guard = 0;
        while let Some(id) = cur {
            guard += 1;
            if guard > 128 { break; }
            if id == ancestor { return true; }
            cur = self.entities.iter().find(|e| e.id == id).and_then(|e| e.parent);
        }
        false
    }

    pub fn set_parent_keep_world(&mut self, child: u64, new_parent: Option<u64>) {
        if let Some(p) = new_parent {
            if p == child || self.is_descendant_of(p, child) { return; }
        }
        let old_world = self.world_matrix(child);
        let new_parent_world = new_parent.map(|pid| self.world_matrix(pid)).unwrap_or(Mat4::IDENTITY);
        let new_local = new_parent_world.inverse() * old_world;

        let (scale, rot, trans) = new_local.to_scale_rotation_translation();
        let (yaw, pitch, roll) = rot.to_euler(EulerRot::YXZ);
        if let Some(e) = self.entities.iter_mut().find(|e| e.id == child) {
            e.parent = new_parent;
            e.transform.position = trans.to_array();
            e.transform.rotation_deg = [pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees()];
            e.transform.scale = scale.to_array();
        }
    }

    pub fn delete_entity(&mut self, id: u64) {
        let mut to_remove = vec![id];
        let mut i = 0;
        while i < to_remove.len() {
            let parent_id = to_remove[i];
            for e in &self.entities {
                if e.parent == Some(parent_id) && !to_remove.contains(&e.id) {
                    to_remove.push(e.id);
                }
            }
            i += 1;
        }
        self.entities.retain(|e| !to_remove.contains(&e.id));
        if let Some(sel) = self.selected_id {
            if to_remove.contains(&sel) {
                self.selected_id = self.entities.last().map(|e| e.id);
            }
        }
    }

    pub fn selected_mut(&mut self) -> Option<&mut Entity> {
        let id = self.selected_id?;
        self.entities.iter_mut().find(|e| e.id == id)
    }

    // --- Снимки и история ---
    pub fn to_snapshot(&self) -> String {
        let data = SceneFile {
            version: 1,
            dimension: self.dimension.clone(),
            next_id: self.next_id,
            selected_id: self.selected_id,
            entities: self.entities.clone(),
        };
        serde_json::to_string(&data).unwrap_or_default()
    }

    pub fn from_snapshot(text: &str) -> Option<Self> {
        let data: SceneFile = serde_json::from_str(text).ok()?;
        let max_id = data.entities.iter().map(|e| e.id).max().unwrap_or(0);
        Some(Self {
            entities: data.entities,
            selected_id: data.selected_id,
            collapsed: HashSet::new(),
            dimension: data.dimension,
            next_id: data.next_id.max(max_id + 1),
        })
    }

    // --- Файл ---
    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("папка сцены: {e}"))?;
        }
        let data = SceneFile {
            version: 1,
            dimension: self.dimension.clone(),
            next_id: self.next_id,
            selected_id: self.selected_id,
            entities: self.entities.clone(),
        };
        let json = serde_json::to_string_pretty(&data).map_err(|e| format!("сериализация сцены: {e}"))?;
        std::fs::write(path, json).map_err(|e| format!("запись сцены: {e}"))
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("чтение сцены: {e}"))?;
        let data: SceneFile = serde_json::from_str(&text).map_err(|e| format!("разбор сцены: {e}"))?;
        let max_id = data.entities.iter().map(|e| e.id).max().unwrap_or(0);
        Ok(Self {
            entities: data.entities,
            selected_id: data.selected_id,
            collapsed: HashSet::new(),
            dimension: data.dimension,
            next_id: data.next_id.max(max_id + 1),
        })
    }

    // --- Копирование / вставка ---
    pub fn subtree_entities(&self, root: u64) -> Vec<Entity> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if let Some(e) = self.entities.iter().find(|e| e.id == id) {
                out.push(e.clone());
                for c in self.children_of(Some(id)) {
                    stack.push(c);
                }
            }
        }
        out
    }

    pub fn paste_entities(&mut self, entities: &[Entity], offset: [f32; 3]) -> Option<u64> {
        if entities.is_empty() { return None; }
        let mut id_map: HashMap<u64, u64> = HashMap::new();
        for e in entities {
            let new_id = self.next_id;
            self.next_id += 1;
            id_map.insert(e.id, new_id);
        }
        let mut selected = None;
        for e in entities {
            let mut ne = e.clone();
            ne.id = id_map[&e.id];
            ne.parent = e.parent.and_then(|p| id_map.get(&p).copied());
            if ne.parent.is_none() {
                ne.transform.position[0] += offset[0];
                ne.transform.position[1] += offset[1];
                ne.transform.position[2] += offset[2];
            }
            if selected.is_none() && e.id == entities[0].id {
                selected = Some(ne.id);
            }
            self.entities.push(ne);
        }
        if let Some(sel) = selected {
            self.selected_id = Some(sel);
        }
        selected
    }
}
