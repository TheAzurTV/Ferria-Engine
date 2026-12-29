//! Редактор: меню, вкладки, Scene Graph с DnD и иконками, Инспектор, GPU-viewport.

pub mod code;
pub mod files;
pub mod gpu;
pub mod hotkeys;
pub mod scene;
pub mod settings_ui;
pub mod viewport;

use eframe::egui;
use ferria_core::{EngineSettings, ViewMode};
use ferria_project::ProjectEntry;
use gpu::RenderData;
use scene::{Entity, EntityKind, Scene};
use settings_ui::{ProjectSettingsWindowState, SettingsWindowState};
use std::sync::{Arc, Mutex};

pub enum EditorAction { None, BackToLauncher }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceTab { Files, Scene, Code }

#[derive(Default)]
pub struct TreeDndState {
    pub dragging: Option<u64>,
    pub hover_target: Option<u64>,
    pub hover_root: bool,
    pub rows: Vec<(u64, egui::Rect)>,
    pub root_rect: Option<egui::Rect>,
}

pub struct SceneHistory {
    pub undo_stack: Vec<String>,
    pub redo_stack: Vec<String>,
    pub last_snapshot: String,
    pub pending_snapshot: Option<String>,
}

impl SceneHistory {
    pub fn new(scene: &Scene) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_snapshot: scene.to_snapshot(),
            pending_snapshot: None,
        }
    }

    pub fn undo(&mut self, scene: &mut Scene) {
        if let Some(snap) = self.undo_stack.pop() {
            let current = scene.to_snapshot();
            self.redo_stack.push(current);
            if let Some(restored) = Scene::from_snapshot(&snap) {
                *scene = restored;
                self.last_snapshot = snap;
                self.pending_snapshot = None;
            }
        }
    }

    pub fn redo(&mut self, scene: &mut Scene) {
        if let Some(snap) = self.redo_stack.pop() {
            let current = scene.to_snapshot();
            self.undo_stack.push(current);
            if let Some(restored) = Scene::from_snapshot(&snap) {
                *scene = restored;
                self.last_snapshot = snap;
                self.pending_snapshot = None;
            }
        }
    }
}

pub struct EditorState {
    pub project: ProjectEntry,
    pub settings: EngineSettings,
    pub applied_ui_scale: f32,
    pub scene: Scene,
    pub viewport: viewport::ViewportState,
    pub code: code::CodeState,
    pub files: files::FilesState,
    pub settings_ui: SettingsWindowState,
    pub project_settings_ui: ProjectSettingsWindowState,
    pub active_tab: WorkspaceTab,
    pub status: String,
    pub gpu_data: Arc<Mutex<RenderData>>,
    pub target_format: wgpu::TextureFormat,
    pub tree_dnd: TreeDndState,
    pub history: SceneHistory,
    pub clipboard: Option<Vec<Entity>>,
}

impl EditorState {
    pub fn new(project: ProjectEntry, target_format: wgpu::TextureFormat) -> Self {
        let settings = ferria_core::load_settings();
        let applied_ui_scale = settings.ui_scale.clamp(0.8, 1.4);

        let scene_path = project.path.join("scenes").join("main.scene.json");
        let scene = if scene_path.exists() {
            Scene::load_from_file(&scene_path).unwrap_or_else(|_| Scene::new(&project.dimension))
        } else {
            Scene::new(&project.dimension)
        };
        let history = SceneHistory::new(&scene);

        let code = code::CodeState::new(&project.path);
        let files = files::FilesState::new(&project.path);
        let settings_ui = SettingsWindowState::new(&settings);
        let project_settings_ui = ProjectSettingsWindowState::new();

        Self {
            project, settings, applied_ui_scale, scene,
            viewport: viewport::ViewportState::default(),
            code, files, settings_ui, project_settings_ui,
            active_tab: WorkspaceTab::Scene,
            status: "Редактор Ferria Engine готов.".into(),
            gpu_data: Arc::new(Mutex::new(RenderData::default())),
            target_format,
            tree_dnd: TreeDndState::default(),
            history,
            clipboard: None,
        }
    }

    fn handle_hotkeys(&mut self, ctx: &egui::Context) {
        if self.settings_ui.capture_action.is_some() {
            return;
        }
        let wants_kb = ctx.wants_keyboard_input();
        let bindings = self.settings.hotkeys.bindings.clone();

        for b in bindings {
            let Some(parsed) = hotkeys::parse_combo(&b.combo) else { continue; };
            if wants_kb && b.action != "file.save" { continue; }
            if !hotkeys::is_combo_pressed(ctx, &parsed) { continue; }

            let mut handled = true;
            match b.action.as_str() {
                "gizmo.move" => self.viewport.gizmo_mode = viewport::GizmoMode::Translate,
                "gizmo.rotate" => self.viewport.gizmo_mode = viewport::GizmoMode::Rotate,
                "gizmo.scale" => self.viewport.gizmo_mode = viewport::GizmoMode::Scale,
                "view.grid" => self.settings.show_grid = !self.settings.show_grid,
                "view.axes" => self.settings.show_axes = !self.settings.show_axes,
                "view.camera_reset" => {
                    self.viewport.cam = viewport::Camera3D::default();
                    self.viewport.pan_2d = egui::Vec2::ZERO;
                    self.viewport.zoom_2d = 1.0;
                }
                "edit.undo" => {
                    match self.active_tab {
                        WorkspaceTab::Files => {
                            self.files.undo(&mut self.status);
                        }
                        _ => {
                            self.history.undo(&mut self.scene);
                            self.status = "Отменено (Undo)".into();
                        }
                    }
                }
                "edit.redo" => {
                    self.history.redo(&mut self.scene);
                    self.status = "Повторено (Redo)".into();
                }
                "edit.copy" => {
                    if let Some(sel) = self.scene.selected_id {
                        self.clipboard = Some(self.scene.subtree_entities(sel));
                        self.status = "Скопировано в буфер".into();
                    }
                }
                "edit.paste" => {
                    if let Some(buf) = self.clipboard.clone() {
                        let off = if self.project.dimension == "2d" { [0.5, 0.5, 0.0] } else { [0.5, 0.0, 0.5] };
                        self.scene.paste_entities(&buf, off);
                        self.status = "Вставлено из буфера".into();
                    } else {
                        self.status = "Буфер пуст".into();
                    }
                }
                "edit.duplicate" => {
                    if let Some(sel) = self.scene.selected_id {
                        let buf = self.scene.subtree_entities(sel);
                        let off = if self.project.dimension == "2d" { [0.5, 0.5, 0.0] } else { [0.5, 0.0, 0.5] };
                        self.scene.paste_entities(&buf, off);
                        self.status = "Дублировано".into();
                    }
                }
                "edit.delete" => {
                    if let Some(sel) = self.scene.selected_id {
                        let locked = self.scene.entities.iter().find(|e| e.id == sel).map(|e| e.locked).unwrap_or(false);
                        if !locked {
                            self.scene.delete_entity(sel);
                            self.status = "Удалено".into();
                        } else {
                            self.status = "Объект заблокирован".into();
                        }
                    }
                }
                "file.save" => {
                    save_project_files(&self.scene, &self.project, &mut self.status);
                }
                "ui.scale_up" => {
                    self.settings.ui_scale = (self.settings.ui_scale + 0.05_f32).min(1.4_f32);
                    self.applied_ui_scale = self.settings.ui_scale;
                    ferria_core::save_settings(&self.settings);
                    self.status = format!("Масштаб UI: {:.2}x", self.settings.ui_scale);
                }
                "ui.scale_down" => {
                    self.settings.ui_scale = (self.settings.ui_scale - 0.05_f32).max(0.8_f32);
                    self.applied_ui_scale = self.settings.ui_scale;
                    ferria_core::save_settings(&self.settings);
                    self.status = format!("Масштаб UI: {:.2}x", self.settings.ui_scale);
                }
                "ui.scale_reset" => {
                    self.settings.ui_scale = 1.0_f32;
                    self.applied_ui_scale = 1.0_f32;
                    ferria_core::save_settings(&self.settings);
                    self.status = "Масштаб UI сброшен на 1.0x".into();
                }
                _ => handled = false,
            }
            if handled {
                break;
            }
        }
    }

    fn update_scene_history(&mut self, ctx: &egui::Context) {
        let current = self.scene.to_snapshot();
        let pointer_down = ctx.input(|i| i.pointer.any_down());

        if current != self.history.last_snapshot {
            if pointer_down {
                if self.history.pending_snapshot.is_none() {
                    self.history.pending_snapshot = Some(self.history.last_snapshot.clone());
                }
            } else {
                let base = self.history.pending_snapshot.take()
                    .unwrap_or_else(|| self.history.last_snapshot.clone());
                self.history.undo_stack.push(base);
                if self.history.undo_stack.len() > 100 {
                    self.history.undo_stack.remove(0);
                }
                self.history.redo_stack.clear();
                self.history.last_snapshot = current;
            }
        } else if !pointer_down {
            self.history.pending_snapshot = None;
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> EditorAction {
        ctx.set_visuals(if self.settings.dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() });
        ctx.set_zoom_factor(self.applied_ui_scale);

        self.handle_hotkeys(ctx);
        let action = self.show_ui(ctx);
        self.update_scene_history(ctx);

        action
    }

    fn show_ui(&mut self, ctx: &egui::Context) -> EditorAction {
        let mut action = EditorAction::None;
        let mut open_in_code = false;
        let dim = self.project.dimension.clone();
        let view_mode = if dim == "2d" { ViewMode::TwoD } else { ViewMode::ThreeD };

        let EditorState {
            project, settings, applied_ui_scale, scene, viewport, code, files,
            settings_ui, project_settings_ui, active_tab, status, gpu_data, target_format,
            tree_dnd, ..
        } = self;

        egui::TopBottomPanel::top("ferria_top_bar").show(ctx, |ui| {
            ui.add_space(3.0_f32);
            let project_name = project.name.clone();
            let mut save_requested = false;

            ui.horizontal(|ui| {
                ui.menu_button("Ferria Engine", |ui| {
                    if ui.button("Сохранить проект").clicked() {
                        save_requested = true;
                        ui.close_menu();
                    }
                    if ui.button("Выход из проекта").clicked() {
                        action = EditorAction::BackToLauncher;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Настройки движка").clicked() {
                        settings_ui.open = true;
                        ui.close_menu();
                    }
                    if ui.button("Настройки проекта").clicked() {
                        project_settings_ui.open = true;
                        ui.close_menu();
                    }
                });

                ui.separator();
                ui.label(&project_name);
                let (badge, col) = if dim == "2d" {
                    ("2D", egui::Color32::from_rgb(120, 210, 160))
                } else {
                    ("3D", egui::Color32::from_rgb(240, 170, 70))
                };
                ui.label(egui::RichText::new(badge).monospace().color(col));
                ui.separator();

                ui.selectable_value(active_tab, WorkspaceTab::Scene, "Сцена");
                ui.selectable_value(active_tab, WorkspaceTab::Files, "Файлы");
                ui.selectable_value(active_tab, WorkspaceTab::Code, "Код");
            });

            if save_requested {
                save_project_files(scene, project, status);
            }
            ui.add_space(3.0_f32);
        });

        egui::TopBottomPanel::bottom("ferria_status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(status.as_str());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(format!("Сущностей: {}", scene.entities.len()));
                });
            });
        });

        match *active_tab {
            WorkspaceTab::Scene => {
                egui::SidePanel::left("hierarchy_panel").resizable(true).default_width(280.0_f32).show(ctx, |ui| {
                    ui.heading("Иерархия сцены");
                    ui.add_space(4.0_f32);
                    ui.horizontal_wrapped(|ui| {
                        if dim == "2d" {
                            if ui.button("+ Спрайт").clicked() {
                                let wx = -viewport.pan_2d.x / viewport.zoom_2d;
                                let wy = viewport.pan_2d.y / viewport.zoom_2d;
                                scene.add(EntityKind::Sprite2D, [wx, wy, 0.0], None);
                            }
                        } else {
                            if ui.button("+ Куб").clicked() {
                                let t = viewport.cam.target;
                                scene.add(EntityKind::Cube3D, [t.x, t.y.max(0.5), t.z], None);
                            }
                            if ui.button("+ Свет").clicked() {
                                let t = viewport.cam.target;
                                scene.add(EntityKind::Light, [t.x, t.y + 2.0, t.z], None);
                            }
                        }
                        if ui.button("+ Камера").clicked() {
                            let pos = if dim == "2d" { [0.0, 0.0, 0.0] } else { [0.0, 2.0, 6.0] };
                            scene.add(EntityKind::Camera, pos, None);
                        }
                    });
                    ui.separator();

                    let mut tree_action: Option<TreeAction> = None;
                    egui::ScrollArea::vertical().id_salt("hierarchy_scroll").auto_shrink([false, false]).show(ui, |ui| {
                        tree_dnd.rows.clear();
                        let root_resp = ui.add(egui::Label::new(egui::RichText::new("Корень сцены").weak()));
                        tree_dnd.root_rect = Some(root_resp.rect);
                        draw_tree(ui, scene, tree_dnd, None, 0, &mut tree_action);
                        apply_tree_dnd(ui, scene, tree_dnd, &mut tree_action);
                    });
                    apply_tree_action(scene, tree_action);
                });

                egui::SidePanel::right("inspector_panel").resizable(true).default_width(280.0_f32).show(ctx, |ui| {
                    ui.heading("Инспектор");
                    ui.separator();

                    let selected_id = scene.selected_id;
                    let sel_info: Option<SelInfo> = selected_id.map(|e_id| {
                        let hidden_by = scene.hidden_by_parent(e_id);
                        let candidates: Vec<(u64, String)> = scene.entities.iter()
                            .filter(|c| c.id != e_id && !scene.is_descendant_of(c.id, e_id))
                            .map(|c| (c.id, c.name.clone())).collect();
                        let cur_parent = scene.entities.iter().find(|e| e.id == e_id).and_then(|e| e.parent);
                        let wp = scene.world_position(e_id);
                        let world = scene.world_matrix(e_id);
                        let (w_scale, w_rot, _) = world.to_scale_rotation_translation();
                        let (w_yaw, w_pitch, w_roll) = w_rot.to_euler(glam::EulerRot::YXZ);
                        SelInfo {
                            hidden_by, candidates, cur_parent,
                            world_pos: [wp.x, wp.y, wp.z],
                            world_scale: [w_scale.x, w_scale.y, w_scale.z],
                            world_rot_deg: [w_pitch.to_degrees(), w_yaw.to_degrees(), w_roll.to_degrees()],
                        }
                    });

                    let mut desired_parent: Option<Option<u64>> = None;

                    if let (Some(e), Some(info)) = (scene.selected_mut(), sel_info.as_ref()) {
                        let locked_now = e.locked;
                        ui.horizontal(|ui| {
                            ui.label("Имя:");
                            ui.text_edit_singleline(&mut e.name);
                        });
                        ui.label(format!("Тип: {} ({})", e.kind.label(), e.kind.badge()));
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut e.visible, "Видимый");
                            if let Some(pid) = info.hidden_by {
                                let pname = info.candidates.iter().find(|(id, _)| *id == pid)
                                    .map(|(_, n)| n.as_str()).unwrap_or("родитель");
                                ui.colored_label(egui::Color32::from_rgb(240, 170, 70), format!("скрыт: {pname}"));
                            }
                        });
                        ui.checkbox(&mut e.locked, "Заблокирован (Lock)");
                        ui.horizontal(|ui| {
                            ui.label("Цвет:");
                            ui.color_edit_button_srgb(&mut e.color);
                        });

                        ui.add_enabled_ui(!locked_now, |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Родитель:");
                                let cur_parent = info.cur_parent;
                                egui::ComboBox::from_id_salt("entity_parent_combo")
                                    .selected_text(match cur_parent {
                                        None => "— корень сцены —".to_string(),
                                        Some(pid) => info.candidates.iter().find(|(id, _)| *id == pid)
                                            .map(|(_, n)| n.clone()).unwrap_or_else(|| "?".into()),
                                    })
                                    .show_ui(ui, |ui| {
                                        if ui.selectable_label(cur_parent.is_none(), "— корень сцены —").clicked() {
                                            desired_parent = Some(None);
                                        }
                                        for (cid, cname) in &info.candidates {
                                            if ui.selectable_label(cur_parent == Some(*cid), cname).clicked() {
                                                desired_parent = Some(Some(*cid));
                                            }
                                        }
                                    });
                            });

                            ui.separator();
                            ui.strong("Локальный трансформ");
                            if view_mode == ViewMode::TwoD {
                                ui.horizontal(|ui| {
                                    ui.label("X"); ui.add(egui::DragValue::new(&mut e.transform.position[0]).speed(0.05_f32));
                                    ui.label("Y"); ui.add(egui::DragValue::new(&mut e.transform.position[1]).speed(0.05_f32));
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Поворот Z"); ui.add(egui::DragValue::new(&mut e.transform.rotation_deg[2]).speed(1.0_f32));
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Масштаб X"); ui.add(egui::DragValue::new(&mut e.transform.scale[0]).speed(0.05_f32).range(0.05_f32..=20.0_f32));
                                    ui.label("Y"); ui.add(egui::DragValue::new(&mut e.transform.scale[1]).speed(0.05_f32).range(0.05_f32..=20.0_f32));
                                });
                            } else {
                                ui.horizontal(|ui| {
                                    ui.label("X"); ui.add(egui::DragValue::new(&mut e.transform.position[0]).speed(0.05_f32));
                                    ui.label("Y"); ui.add(egui::DragValue::new(&mut e.transform.position[1]).speed(0.05_f32));
                                    ui.label("Z"); ui.add(egui::DragValue::new(&mut e.transform.position[2]).speed(0.05_f32));
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Поворот X"); ui.add(egui::DragValue::new(&mut e.transform.rotation_deg[0]).speed(1.0_f32));
                                    ui.label("Y"); ui.add(egui::DragValue::new(&mut e.transform.rotation_deg[1]).speed(1.0_f32));
                                    ui.label("Z"); ui.add(egui::DragValue::new(&mut e.transform.rotation_deg[2]).speed(1.0_f32));
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Масштаб X"); ui.add(egui::DragValue::new(&mut e.transform.scale[0]).speed(0.05_f32).range(0.05_f32..=20.0_f32));
                                    ui.label("Y"); ui.add(egui::DragValue::new(&mut e.transform.scale[1]).speed(0.05_f32).range(0.05_f32..=20.0_f32));
                                    ui.label("Z"); ui.add(egui::DragValue::new(&mut e.transform.scale[2]).speed(0.05_f32).range(0.05_f32..=20.0_f32));
                                });
                            }
                            if ui.button("Сбросить локальный трансформ").clicked() {
                                e.transform.position = [0.0; 3];
                                e.transform.rotation_deg = [0.0; 3];
                                e.transform.scale = [1.0; 3];
                            }
                        });

                        ui.separator();
                        ui.strong("Мировой трансформ (вычислено)");
                        ui.monospace(format!("Позиция: X {:.2} Y {:.2} Z {:.2}", info.world_pos[0], info.world_pos[1], info.world_pos[2]));
                        if view_mode == ViewMode::TwoD {
                            ui.monospace(format!("Поворот Z: {:.1}°", info.world_rot_deg[2]));
                            ui.monospace(format!("Масштаб: X {:.2} Y {:.2}", info.world_scale[0], info.world_scale[1]));
                        } else {
                            ui.monospace(format!("Поворот: X {:.1}° Y {:.1}° Z {:.1}°", info.world_rot_deg[0], info.world_rot_deg[1], info.world_rot_deg[2]));
                            ui.monospace(format!("Масштаб: X {:.2} Y {:.2} Z {:.2}", info.world_scale[0], info.world_scale[1], info.world_scale[2]));
                        }
                    } else {
                        ui.weak("Выбери объект в иерархии или кликни по нему во вьюпорте.");
                    }

                    if let (Some(sel), Some(np)) = (selected_id, desired_parent) {
                        scene.set_parent_keep_world(sel, np);
                    }
                });

                egui::CentralPanel::default().show(ctx, |ui| {
                    viewport::render_viewport(
                        ui, scene, viewport, view_mode, settings, gpu_data, *target_format,
                    );
                });
            }
            WorkspaceTab::Files => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    files::render_files_tab(ui, &project.path, files, code, status, &mut open_in_code);
                });
            }
            WorkspaceTab::Code => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    code::render_code_tab(ui, &project.path, code, settings, status);
                });
            }
        }

        if open_in_code { *active_tab = WorkspaceTab::Code; }

        settings_ui::show_settings_window(ctx, settings_ui, settings, applied_ui_scale, status);
        settings_ui::show_project_settings_window(ctx, project_settings_ui, project, status);

        action
    }
}

fn save_project_files(scene: &Scene, project: &ProjectEntry, status: &mut String) {
    let scene_path = project.path.join("scenes").join("main.scene.json");
    let res_scene = scene.save_to_file(&scene_path);
    let res_manifest = ferria_project::save_project(project);
    match (res_scene, res_manifest) {
        (Ok(()), Ok(())) => {
            ferria_project::add_to_recent(project.clone());
            *status = format!("Проект сохранён: {}", scene_path.display());
        }
        (Err(e), _) => *status = format!("Ошибка сцены: {e}"),
        (_, Err(e)) => *status = format!("Ошибка манифеста: {e}"),
    }
}

struct SelInfo {
    hidden_by: Option<u64>,
    candidates: Vec<(u64, String)>,
    cur_parent: Option<u64>,
    world_pos: [f32; 3],
    world_scale: [f32; 3],
    world_rot_deg: [f32; 3],
}

enum TreeAction {
    Select(u64),
    ToggleVisible(u64, bool),
    ToggleLocked(u64, bool),
    ToggleCollapse(u64),
    Delete(u64),
    Detach(u64),
    MakeChild { child: u64, parent: u64 },
    AddChild { parent: u64, kind: EntityKind },
    MoveToParent { child: u64, parent: Option<u64> },
}

fn apply_tree_action(scene: &mut Scene, action: Option<TreeAction>) {
    let Some(action) = action else { return; };
    match action {
        TreeAction::Select(id) => scene.selected_id = Some(id),
        TreeAction::ToggleVisible(id, visible) => {
            if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) { e.visible = visible; }
        }
        TreeAction::ToggleLocked(id, locked) => {
            if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) { e.locked = locked; }
        }
        TreeAction::ToggleCollapse(id) => {
            if !scene.collapsed.remove(&id) { scene.collapsed.insert(id); }
        }
        TreeAction::Delete(id) => scene.delete_entity(id),
        TreeAction::Detach(id) => scene.set_parent_keep_world(id, None),
        TreeAction::MakeChild { child, parent } => {
            scene.set_parent_keep_world(child, Some(parent));
            scene.collapsed.remove(&parent);
        }
        TreeAction::AddChild { parent, kind } => {
            let base = scene.world_position(parent);
            let offset = if kind == EntityKind::Sprite2D { [base.x + 0.8, base.y, 0.0] } else { [base.x + 0.8, base.y, base.z] };
            scene.add(kind, offset, Some(parent));
        }
        TreeAction::MoveToParent { child, parent } => {
            scene.set_parent_keep_world(child, parent);
            if let Some(pid) = parent { scene.collapsed.remove(&pid); }
        }
    }
}

fn badge_color(kind: EntityKind) -> egui::Color32 {
    match kind {
        EntityKind::Cube3D => egui::Color32::from_rgb(240, 170, 70),
        EntityKind::Sprite2D => egui::Color32::from_rgb(120, 210, 160),
        EntityKind::Camera => egui::Color32::from_rgb(110, 170, 255),
        EntityKind::Light => egui::Color32::from_rgb(255, 235, 130),
    }
}

fn icon_arrow(ui: &mut egui::Ui, expanded: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
    let painter = ui.painter();
    let c = rect.center();
    let col = if resp.hovered() { ui.visuals().widgets.hovered.fg_stroke.color } else { ui.visuals().weak_text_color() };
    let pts = if expanded {
        vec![c + egui::vec2(-5.0, -2.5), c + egui::vec2(5.0, -2.5), c + egui::vec2(0.0, 3.5)]
    } else {
        vec![c + egui::vec2(-2.5, -5.0), c + egui::vec2(-2.5, 5.0), c + egui::vec2(3.5, 0.0)]
    };
    painter.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
    resp
}

fn icon_eye(ui: &mut egui::Ui, visible: bool, dimmed: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
    let painter = ui.painter();
    let c = rect.center();
    let base = if dimmed || !visible { ui.visuals().weak_text_color() } else { ui.visuals().text_color() };
    let col = if resp.hovered() { ui.visuals().widgets.hovered.fg_stroke.color } else { base };
    if visible {
        painter.circle_stroke(c, 5.5, egui::Stroke::new(1.5_f32, col));
        painter.circle_filled(c, 2.0, col);
    } else {
        let weak = ui.visuals().weak_text_color();
        painter.circle_stroke(c, 5.5, egui::Stroke::new(1.5_f32, weak));
        painter.line_segment([c + egui::vec2(-5.0, 5.0), c + egui::vec2(5.0, -5.0)], egui::Stroke::new(1.5_f32, weak));
    }
    resp
}

fn icon_lock(ui: &mut egui::Ui, locked: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
    let painter = ui.painter();
    let c = rect.center();
    let base = if locked { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let col = if resp.hovered() { ui.visuals().widgets.hovered.fg_stroke.color } else { base };
    let body = egui::Rect::from_center_size(c + egui::vec2(0.0, 2.5), egui::vec2(10.0, 8.0));
    painter.rect_filled(body, 1.5_f32, col);
    let shackle_center = if locked { c + egui::vec2(0.0, -2.0) } else { c + egui::vec2(3.0, -3.0) };
    let r = 3.3_f32;
    let n = 10;
    let mut prev: Option<egui::Pos2> = None;
    for i in 0..=n {
        let a = std::f32::consts::PI * (i as f32 / n as f32);
        let p = shackle_center + egui::vec2(a.cos() * r, -a.sin() * r);
        if let Some(pp) = prev { painter.line_segment([pp, p], egui::Stroke::new(1.7_f32, col)); }
        prev = Some(p);
    }
    painter.line_segment([shackle_center + egui::vec2(-r, 0.0), c + egui::vec2(-4.5, -1.5)], egui::Stroke::new(1.7_f32, col));
    if locked {
        painter.line_segment([shackle_center + egui::vec2(r, 0.0), c + egui::vec2(4.5, -1.5)], egui::Stroke::new(1.7_f32, col));
    }
    resp
}

fn draw_tree(
    ui: &mut egui::Ui,
    scene: &Scene,
    dnd: &mut TreeDndState,
    parent: Option<u64>,
    depth: usize,
    action: &mut Option<TreeAction>,
) {
    let children = scene.children_of(parent);
    for id in children {
        let Some(e) = scene.entities.iter().find(|e| e.id == id) else { continue; };
        let has_children = scene.has_children(id);
        let collapsed = scene.collapsed.contains(&id);
        let selected = scene.selected_id == Some(id);
        let effective_visible = scene.is_effectively_visible(id);
        let local_visible = e.visible;
        let locked = e.locked;
        let name = e.name.clone();
        let badge = e.kind.badge();
        let badge_col = badge_color(e.kind);
        let hidden_by_parent = scene.hidden_by_parent(id).is_some();

        let row = ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 14.0);
            if has_children {
                if icon_arrow(ui, !collapsed).clicked() { *action = Some(TreeAction::ToggleCollapse(id)); }
            } else {
                ui.add_space(16.0);
            }
            if icon_eye(ui, local_visible, hidden_by_parent || !effective_visible).clicked() {
                *action = Some(TreeAction::ToggleVisible(id, !local_visible));
            }
            if icon_lock(ui, locked).clicked() {
                *action = Some(TreeAction::ToggleLocked(id, !locked));
            }
            ui.label(egui::RichText::new(format!("[{}]", badge)).monospace().color(badge_col));
            let text_color = if !effective_visible || locked { ui.visuals().weak_text_color() } else { ui.visuals().text_color() };
            let vis = ui.selectable_label(selected, egui::RichText::new(&name).color(text_color));
            let rect = vis.rect;
            let resp = ui.interact(rect, ui.id().with(("tree_item", id)), egui::Sense::click_and_drag());
            if resp.clicked() { *action = Some(TreeAction::Select(id)); }
            if resp.double_clicked() && has_children { *action = Some(TreeAction::ToggleCollapse(id)); }
            if resp.drag_started() && !locked { dnd.dragging = Some(id); }
            resp.context_menu(|ui| {
                if ui.button("Добавить дочерний 3D Куб").clicked() {
                    *action = Some(TreeAction::AddChild { parent: id, kind: EntityKind::Cube3D });
                }
                if ui.button("Добавить дочерний 2D Спрайт").clicked() {
                    *action = Some(TreeAction::AddChild { parent: id, kind: EntityKind::Sprite2D });
                }
                if ui.button("Добавить дочерний Свет").clicked() {
                    *action = Some(TreeAction::AddChild { parent: id, kind: EntityKind::Light });
                }
                if ui.button("Добавить дочернюю Камеру").clicked() {
                    *action = Some(TreeAction::AddChild { parent: id, kind: EntityKind::Camera });
                }
                ui.separator();
                if let Some(sel) = scene.selected_id {
                    if sel != id && !scene.is_descendant_of(sel, id) {
                        if ui.button("Сделать дочерним к выбранному").clicked() {
                            *action = Some(TreeAction::MakeChild { child: id, parent: sel });
                        }
                    }
                }
                if parent.is_some() && ui.button("Отвязать (в корень)").clicked() {
                    *action = Some(TreeAction::Detach(id));
                }
                ui.separator();
                if ui.button("Удалить (с потомками)").clicked() {
                    *action = Some(TreeAction::Delete(id));
                }
            });
        });
        let row_rect = row.response.rect;
        dnd.rows.push((id, row_rect));

        if !collapsed { draw_tree(ui, scene, dnd, Some(id), depth + 1, action); }
    }
}

fn apply_tree_dnd(
    ui: &mut egui::Ui,
    scene: &Scene,
    dnd: &mut TreeDndState,
    action: &mut Option<TreeAction>,
) {
    let Some(child) = dnd.dragging else {
        dnd.hover_target = None;
        dnd.hover_root = false;
        return;
    };

    let pointer = ui.input(|i| i.pointer.interact_pos());
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let primary_released = ui.input(|i| i.pointer.primary_released());

    dnd.hover_target = None;
    dnd.hover_root = false;

    if let Some(pos) = pointer {
        let mut over_row = false;
        for (id, rect) in dnd.rows.iter().rev() {
            if rect.contains(pos) {
                over_row = true;
                if *id != child && !scene.is_descendant_of(*id, child) {
                    if let Some(e) = scene.entities.iter().find(|e| e.id == *id) {
                        if !e.locked { dnd.hover_target = Some(*id); }
                    }
                }
                break;
            }
        }
        if !over_row {
            if let Some(rr) = dnd.root_rect {
                if rr.contains(pos) || (pos.y > rr.bottom() && ui.clip_rect().contains(pos)) {
                    dnd.hover_root = true;
                }
            }
        }

        if let Some(e) = scene.entities.iter().find(|e| e.id == child) {
            ui.painter().text(
                pos + egui::vec2(14.0, 14.0),
                egui::Align2::LEFT_TOP,
                &e.name,
                egui::FontId::proportional(12.0_f32),
                ui.visuals().text_color(),
            );
        }

        let accent = egui::Color32::from_rgb(255, 190, 60);
        if let Some(target) = dnd.hover_target {
            if let Some((_, rect)) = dnd.rows.iter().find(|(id, _)| *id == target) {
                ui.painter().rect_stroke(
                    rect.expand(2.0),
                    3.0_f32,
                    egui::Stroke::new(2.0_f32, accent),
                );
            }
        } else if dnd.hover_root {
            if let Some(rr) = dnd.root_rect {
                ui.painter().rect_stroke(
                    rr.expand(2.0),
                    3.0_f32,
                    egui::Stroke::new(2.0_f32, accent),
                );
            }
        }
    }

    if primary_released || !primary_down {
        if let Some(target) = dnd.hover_target {
            *action = Some(TreeAction::MoveToParent { child, parent: Some(target) });
        } else if dnd.hover_root {
            *action = Some(TreeAction::MoveToParent { child, parent: None });
        }
        dnd.dragging = None;
        dnd.hover_target = None;
        dnd.hover_root = false;
    }
}
