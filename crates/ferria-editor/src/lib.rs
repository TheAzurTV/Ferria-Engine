//! Редактор: меню Ferria Engine, вкладки, Scene Graph, Инспектор, GPU-viewport.

pub mod code;
pub mod files;
pub mod gpu;
pub mod scene;
pub mod settings_ui;
pub mod viewport;

use eframe::egui;
use ferria_core::{EngineSettings, ViewMode};
use ferria_project::ProjectEntry;
use gpu::RenderData;
use scene::{EntityKind, Scene};
use settings_ui::{ProjectSettingsWindowState, SettingsWindowState};
use std::sync::{Arc, Mutex};

pub enum EditorAction { None, BackToLauncher }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceTab { Files, Scene, Code }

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
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> EditorAction {
        ctx.set_visuals(if self.settings.dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() });
        ctx.set_zoom_factor(self.applied_ui_scale);

        let mut action = EditorAction::None;
        let mut open_in_code = false;
        let dim = self.project.dimension.clone();
        let view_mode = if dim == "2d" { ViewMode::TwoD } else { ViewMode::ThreeD };

        let EditorState {
            project, settings, applied_ui_scale, scene, viewport, code, files,
            settings_ui, project_settings_ui, active_tab, status, gpu_data, target_format,
        } = self;

        egui::TopBottomPanel::top("ferria_top_bar").show(ctx, |ui| {
            ui.add_space(3.0_f32);
            let project_name = project.name.clone();
            let mut save_requested = false;

            ui.horizontal(|ui| {
                // Меню приложения — все действия здесь
                ui.menu_button("Ferria Engine ▾", |ui| {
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
                // Кнопок справа больше нет — всё в меню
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
                egui::SidePanel::left("hierarchy_panel").resizable(true).default_width(240.0_f32).show(ctx, |ui| {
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
                    egui::ScrollArea::vertical().id_salt("hierarchy_scroll").show(ui, |ui| {
                        ui.weak("Корень сцены");
                        draw_tree(ui, scene, None, 0, &mut tree_action);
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
                        ui.horizontal(|ui| {
                            ui.label("Имя:");
                            ui.text_edit_singleline(&mut e.name);
                        });
                        ui.label(format!("Тип: {} ({})", e.kind.label(), e.kind.badge()));
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut e.visible, "Видимый (локально)");
                            if let Some(pid) = info.hidden_by {
                                let pname = info.candidates.iter().find(|(id, _)| *id == pid)
                                    .map(|(_, n)| n.as_str()).unwrap_or("родитель");
                                ui.colored_label(egui::Color32::from_rgb(240, 170, 70), format!("скрыт: {pname}"));
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Цвет:");
                            ui.color_edit_button_srgb(&mut e.color);
                        });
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
    let res_scene = scene.save_to_file(&scene_path, &project.dimension);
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
    ToggleCollapse(u64),
    Delete(u64),
    Detach(u64),
    MakeChild { child: u64, parent: u64 },
    AddChild { parent: u64, kind: EntityKind },
}

fn apply_tree_action(scene: &mut Scene, action: Option<TreeAction>) {
    let Some(action) = action else { return; };
    match action {
        TreeAction::Select(id) => scene.selected_id = Some(id),
        TreeAction::ToggleVisible(id, visible) => {
            if let Some(e) = scene.entities.iter_mut().find(|e| e.id == id) { e.visible = visible; }
        }
        TreeAction::ToggleCollapse(id) => {
            if !scene.collapsed.remove(&id) { scene.collapsed.insert(id); }
        }
        TreeAction::Delete(id) => scene.delete_entity(id),
        TreeAction::Detach(id) => scene.set_parent_keep_world(id, None),
        TreeAction::MakeChild { child, parent } => scene.set_parent_keep_world(child, Some(parent)),
        TreeAction::AddChild { parent, kind } => {
            let base = scene.world_position(parent);
            let offset = if kind == EntityKind::Sprite2D { [base.x + 0.8, base.y, 0.0] } else { [base.x + 0.8, base.y, base.z] };
            scene.add(kind, offset, Some(parent));
        }
    }
}

fn draw_tree(
    ui: &mut egui::Ui,
    scene: &Scene,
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
        let name = e.name.clone();
        let badge = e.kind.badge();
        let hidden_by_parent = scene.hidden_by_parent(id).is_some();

        ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 16.0);
            if has_children {
                let arrow = if collapsed { "▸" } else { "▾" };
                if ui.add(egui::Button::new(arrow).frame(false)).clicked() {
                    *action = Some(TreeAction::ToggleCollapse(id));
                }
            } else {
                ui.add_space(16.0_f32);
            }
            let mut vis = local_visible;
            if ui.checkbox(&mut vis, "").changed() {
                *action = Some(TreeAction::ToggleVisible(id, vis));
            }
            let text_color = if !effective_visible { ui.visuals().weak_text_color() } else { ui.visuals().text_color() };
            let label = format!("[{badge}] {name}");
            let resp = ui.selectable_label(selected, egui::RichText::new(label).color(text_color));
            if resp.clicked() { *action = Some(TreeAction::Select(id)); }
            if resp.double_clicked() && has_children { *action = Some(TreeAction::ToggleCollapse(id)); }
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
        let _ = hidden_by_parent;
        if !collapsed { draw_tree(ui, scene, Some(id), depth + 1, action); }
    }
}
