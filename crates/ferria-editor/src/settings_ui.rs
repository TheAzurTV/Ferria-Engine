//! Отдельное окно настроек движка.

use eframe::egui;
use ferria_project::ProjectEntry;
use ferria_core::{CodeEditorBackend, EngineSettings, RendererBackend, ScriptLanguage};

pub struct SettingsWindowState {
    pub open: bool,
    pub pending_ui_scale: f32,
}
impl SettingsWindowState {
    pub fn new(settings: &EngineSettings) -> Self {
        Self { open: false, pending_ui_scale: settings.ui_scale }
    }
}

pub fn show_settings_window(
    ctx: &egui::Context,
    state: &mut SettingsWindowState,
    settings: &mut EngineSettings,
    applied_ui_scale: &mut f32,
    status: &mut String,
) {
    let mut open = state.open;
    egui::Window::new("Настройки движка")
        .open(&mut open).resizable(false).collapsible(false).default_width(440.0_f32)
        .show(ctx, |ui| {
            ui.heading("Интерфейс");
            ui.horizontal(|ui| {
                ui.label("Масштаб UI:");
                ui.add(egui::Slider::new(&mut state.pending_ui_scale, 0.8_f32..=1.4_f32).show_value(true));
                if ui.button("Применить").clicked() {
                    *applied_ui_scale = state.pending_ui_scale;
                    settings.ui_scale = state.pending_ui_scale;
                    *status = format!("Масштаб UI применён: {:.2}x", *applied_ui_scale);
                }
                if ui.button("Сброс 1.0").clicked() {
                    state.pending_ui_scale = 1.0_f32;
                    *applied_ui_scale = 1.0_f32;
                    settings.ui_scale = 1.0_f32;
                    *status = "Масштаб UI сброшен на 1.0x".into();
                }
            });
            ui.checkbox(&mut settings.dark_mode, "Тёмная тема (применяется сразу)");

            ui.separator();
            ui.heading("Рендер");
            egui::ComboBox::from_id_salt("settings_renderer")
                .selected_text(match settings.renderer {
                    RendererBackend::OpenGl => "OpenGL (Glow)",
                    RendererBackend::Vulkan => "Vulkan (wgpu)",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.renderer, RendererBackend::OpenGl, "OpenGL (Glow)");
                    ui.selectable_value(&mut settings.renderer, RendererBackend::Vulkan, "Vulkan (wgpu)");
                });
            ui.weak("Применяется после перезапуска. Vulkan использует GPU-пайплайн wgpu.");
            ui.add(egui::Slider::new(&mut settings.camera_fov, 30.0_f32..=90.0_f32).text("FOV 3D (°)"));

            ui.separator();
            ui.heading("Сетка и камера");
            ui.checkbox(&mut settings.show_grid, "Показывать сетку");
            ui.checkbox(&mut settings.show_axes, "Показывать оси");
            ui.add(egui::Slider::new(&mut settings.grid_extent, 2_u32..=40_u32).text("Размер сетки"));
            ui.add(egui::Slider::new(&mut settings.camera_sensitivity, 0.3_f32..=3.0_f32).text("Чувствительность мыши"));

            ui.separator();
            ui.heading("Скриптинг и код");
            egui::ComboBox::from_id_salt("settings_script_lang")
                .selected_text(match settings.script_language {
                    ScriptLanguage::Lua => "Lua (LuaJIT)", ScriptLanguage::Rust => "Rust", ScriptLanguage::Cpp => "C / C++",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.script_language, ScriptLanguage::Lua, "Lua (LuaJIT)");
                    ui.selectable_value(&mut settings.script_language, ScriptLanguage::Rust, "Rust");
                    ui.selectable_value(&mut settings.script_language, ScriptLanguage::Cpp, "C / C++");
                });
            egui::ComboBox::from_id_salt("settings_code_backend")
                .selected_text(match settings.code_editor {
                    CodeEditorBackend::BuiltIn => "Встроенный (Ferria Code)",
                    CodeEditorBackend::VsCode => "VS Code",
                    CodeEditorBackend::Neovim => "Neovim",
                    CodeEditorBackend::Helix => "Helix",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.code_editor, CodeEditorBackend::BuiltIn, "Встроенный (Ferria Code)");
                    ui.selectable_value(&mut settings.code_editor, CodeEditorBackend::VsCode, "VS Code");
                    ui.selectable_value(&mut settings.code_editor, CodeEditorBackend::Neovim, "Neovim");
                    ui.selectable_value(&mut settings.code_editor, CodeEditorBackend::Helix, "Helix");
                });

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Сохранить настройки").clicked() {
                    ferria_core::save_settings(settings);
                    *status = "Настройки сохранены в ~/.config/ferria/settings.json".into();
                }
                if ui.button("Сброс всех настроек").clicked() {
                    *settings = EngineSettings::default();
                    state.pending_ui_scale = 1.0_f32;
                    *applied_ui_scale = 1.0_f32;
                    ferria_core::save_settings(settings);
                    *status = "Настройки сброшены к значениям по умолчанию".into();
                }
            });
        });
    state.open = open;
}

pub struct ProjectSettingsWindowState {
    pub open: bool,
}

impl ProjectSettingsWindowState {
    pub fn new() -> Self {
        Self { open: false }
    }
}

pub fn show_project_settings_window(
    ctx: &egui::Context,
    state: &mut ProjectSettingsWindowState,
    project: &mut ProjectEntry,
    status: &mut String,
) {
    let mut open = state.open;
    egui::Window::new("Настройки проекта")
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(420.0_f32)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Имя проекта:");
                ui.text_edit_singleline(&mut project.name);
            });
            ui.horizontal(|ui| {
                ui.label("Язык скриптов по умолчанию:");
                egui::ComboBox::from_id_salt("project_default_lang")
                    .selected_text(match project.default_language.as_str() {
                        "rust" => "Rust",
                        "lua" => "Lua (LuaJIT)",
                        "cpp" => "C / C++",
                        _ => "Lua (LuaJIT)",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut project.default_language, "rust".into(), "Rust");
                        ui.selectable_value(&mut project.default_language, "lua".into(), "Lua (LuaJIT)");
                        ui.selectable_value(&mut project.default_language, "cpp".into(), "C / C++");
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Размерность:");
                ui.weak(if project.dimension == "2d" { "2D" } else { "3D" });
            });
            ui.weak("Размерность задаётся при создании проекта и не меняется.");
            ui.separator();
            ui.label(format!("Путь: {}", project.path.display()));
            ui.label(format!("Версия движка: {}", project.engine_version));
            ui.separator();
            if ui.button("Сохранить настройки проекта").clicked() {
                match ferria_project::save_project(project) {
                    Ok(()) => {
                        ferria_project::add_to_recent(project.clone());
                        *status = "Настройки проекта сохранены".into();
                    }
                    Err(e) => *status = format!("Ошибка сохранения: {e}"),
                }
            }
        });
    state.open = open;
}
