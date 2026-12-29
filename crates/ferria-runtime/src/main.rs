use eframe::egui;
use ferria_core::{EngineSettings, RendererBackend};
use ferria_editor::{EditorAction, EditorState};
use ferria_project::ProjectEntry;
use std::path::PathBuf;

enum Screen {
    Launcher,
    Editor(EditorState),
}

struct FerriaApp {
    screen: Screen,
    recent_projects: Vec<ProjectEntry>,
    show_create_dialog: bool,
    new_project_name: String,
    new_project_dim: String,
    new_project_lang: String,
    new_project_renderer: String,
    new_project_parent: Option<PathBuf>,
    status_message: String,
    settings: EngineSettings,
    settings_ui: ferria_editor::settings_ui::SettingsWindowState,
    applied_ui_scale: f32,
    target_format: wgpu::TextureFormat,
}

impl FerriaApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = ferria_core::load_settings();
        let settings_ui = ferria_editor::settings_ui::SettingsWindowState::new(&settings);
        let applied_ui_scale = settings.ui_scale.clamp(0.8, 1.4);
        let target_format = cc
            .wgpu_render_state
            .as_ref()
            .map(|rs| rs.target_format)
            .unwrap_or(wgpu::TextureFormat::Bgra8UnormSrgb);
        let renderer_str = match settings.renderer {
            RendererBackend::OpenGl => "opengl",
            RendererBackend::Vulkan => "vulkan",
        }
        .to_string();

        Self {
            screen: Screen::Launcher,
            recent_projects: ferria_project::load_recent(),
            show_create_dialog: false,
            new_project_name: String::from("MyFerriaGame"),
            new_project_dim: "3d".into(),
            new_project_lang: "rust".into(),
            new_project_renderer: renderer_str,
            new_project_parent: None,
            status_message: String::new(),
            settings,
            settings_ui,
            applied_ui_scale,
            target_format,
        }
    }

    fn enter_editor(&mut self, entry: ProjectEntry) {
        let rb = if entry.renderer == "vulkan" {
            RendererBackend::Vulkan
        } else {
            RendererBackend::OpenGl
        };
        self.settings.renderer = rb;
        ferria_core::save_settings(&self.settings);

        self.status_message = format!("Открыт проект: {}", entry.name);
        self.recent_projects = ferria_project::load_recent();
        self.screen = Screen::Editor(EditorState::new(entry, self.target_format));
    }
}

impl eframe::App for FerriaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut back = false;
        if let Screen::Editor(editor) = &mut self.screen {
            if let EditorAction::BackToLauncher = editor.show(ctx) {
                back = true;
            }
        }
        if back {
            self.recent_projects = ferria_project::load_recent();
            self.settings = ferria_core::load_settings();
            self.screen = Screen::Launcher;
        }

        if matches!(&self.screen, Screen::Launcher) {
            ctx.set_visuals(if self.settings.dark_mode {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            ctx.set_zoom_factor(self.applied_ui_scale);

            egui::CentralPanel::default().show(ctx, |ui| {
                ui.add_space(24.0_f32);
                ui.vertical_centered(|ui| {
                    ui.heading("Ferria Engine");
                    ui.add_space(20.0_f32);

                    ui.horizontal(|ui| {
                        if ui.button("+ Создать проект").clicked() {
                            self.show_create_dialog = true;
                            self.new_project_parent = None;
                        }
                        if ui.button("Открыть проект").clicked() {
                            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                match ferria_project::open_project(&path) {
                                    Ok(entry) => self.enter_editor(entry),
                                    Err(e) => self.status_message = format!("Ошибка: {e}"),
                                }
                            }
                        }
                        if ui.button("Настройки").clicked() {
                            self.settings_ui.open = !self.settings_ui.open;
                        }
                    });

                    if self.show_create_dialog {
                        ui.add_space(12.0_f32);
                        ui.group(|ui| {
                            ui.strong("Создание нового проекта");
                            ui.horizontal(|ui| {
                                ui.label("Имя:");
                                ui.text_edit_singleline(&mut self.new_project_name);
                            });
                            ui.horizontal(|ui| {
                                ui.label("Проект:");
                                ui.selectable_value(&mut self.new_project_dim, "2d".into(), "2D");
                                ui.selectable_value(&mut self.new_project_dim, "3d".into(), "3D");
                            });
                            ui.horizontal(|ui| {
                                ui.label("Язык:");
                                ui.selectable_value(&mut self.new_project_lang, "rust".into(), "Rust");
                                ui.selectable_value(&mut self.new_project_lang, "lua".into(), "Lua (LuaJIT)");
                                ui.selectable_value(&mut self.new_project_lang, "cpp".into(), "C / C++");
                            });
                            ui.horizontal(|ui| {
                                ui.label("Рендерер:");
                                ui.selectable_value(&mut self.new_project_renderer, "opengl".into(), "OpenGL");
                                ui.selectable_value(&mut self.new_project_renderer, "vulkan".into(), "Vulkan");
                            });
                            ui.horizontal(|ui| {
                                ui.label("Папка:");
                                let folder_text = self
                                    .new_project_parent
                                    .as_ref()
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_else(|| "не выбрана".into());
                                ui.weak(folder_text);
                                if ui.button("Выбрать папку").clicked() {
                                    if let Some(parent) = rfd::FileDialog::new().pick_folder() {
                                        self.new_project_parent = Some(parent);
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                let can_create = self.new_project_parent.is_some()
                                    && !self.new_project_name.trim().is_empty();
                                if ui.add_enabled(can_create, egui::Button::new("Готово")).clicked() {
                                    if let Some(parent) = self.new_project_parent.clone() {
                                        match ferria_project::create_project(
                                            &parent,
                                            &self.new_project_name,
                                            &self.new_project_dim,
                                            &self.new_project_lang,
                                            &self.new_project_renderer,
                                        ) {
                                            Ok(entry) => {
                                                self.show_create_dialog = false;
                                                self.new_project_parent = None;
                                                self.enter_editor(entry);
                                            }
                                            Err(e) => self.status_message = format!("Ошибка: {e}"),
                                        }
                                    }
                                }
                                if ui.button("Отмена").clicked() {
                                    self.show_create_dialog = false;
                                    self.new_project_parent = None;
                                }
                            });
                        });
                    }

                    ui.add_space(20.0_f32);
                    ui.separator();
                    ui.strong("Недавние проекты");
                    if self.recent_projects.is_empty() {
                        ui.weak("Пока пусто.");
                    } else {
                        let mut to_open: Option<ProjectEntry> = None;
                        let mut to_remove: Option<PathBuf> = None;
                        for entry in &self.recent_projects {
                            ui.horizontal(|ui| {
                                let dim = if entry.dimension == "2d" { "2D" } else { "3D" };
                                let ren = if entry.renderer == "vulkan" { "Vk" } else { "GL" };
                                if ui
                                    .button(format!(
                                        "[{}|{}] {} — {}",
                                        dim,
                                        ren,
                                        entry.name,
                                        entry.path.display()
                                    ))
                                    .clicked()
                                {
                                    to_open = Some(entry.clone());
                                }
                                if ui.small_button("x").on_hover_text("Убрать из недавних").clicked() {
                                    to_remove = Some(entry.path.clone());
                                }
                            });
                        }
                        if let Some(p) = to_remove {
                            self.recent_projects = ferria_project::remove_from_recent(&p);
                            self.status_message = "Убран из недавних.".into();
                        }
                        if let Some(entry) = to_open {
                            self.enter_editor(entry);
                        }
                    }

                    if !self.status_message.is_empty() {
                        ui.add_space(8.0_f32);
                        ui.label(&self.status_message);
                    }
                });
            });

            ferria_editor::settings_ui::show_settings_window(
                ctx,
                &mut self.settings_ui,
                &mut self.settings,
                &mut self.applied_ui_scale,
                &mut self.status_message,
            );
        }
    }
}

fn main() -> eframe::Result<()> {
    env_logger::init();

    // Бэкенд (GL или Vulkan) выбирается через переменную окружения WGPU_BACKEND.
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1600.0, 900.0]).with_min_inner_size([1000.0, 600.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "Ferria Engine",
        options,
        Box::new(|cc| Ok(Box::new(FerriaApp::new(cc)))),
    )
}
