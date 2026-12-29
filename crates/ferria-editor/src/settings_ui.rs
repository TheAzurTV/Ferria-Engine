//! Окна настроек: вкладки в стиле Blender + гибкие горячие клавиши.

use eframe::egui;
use ferria_core::{
    CodeEditorBackend, EngineSettings, HotkeySettings, KeyBinding, RendererBackend, ScriptLanguage,
};
use ferria_project::ProjectEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Interface,
    Viewport,
    Render,
    Scripting,
    Hotkeys,
    System,
}

impl SettingsTab {
    fn title(&self) -> &'static str {
        match self {
            SettingsTab::Interface => "Интерфейс",
            SettingsTab::Viewport => "Вьюпорт",
            SettingsTab::Render => "Рендер",
            SettingsTab::Scripting => "Скриптинг",
            SettingsTab::Hotkeys => "Горячие клавиши",
            SettingsTab::System => "Система",
        }
    }
}

pub struct SettingsWindowState {
    pub open: bool,
    pub pending_ui_scale: f32,
    pub active_tab: SettingsTab,
    pub capture_action: Option<String>,
}

impl SettingsWindowState {
    pub fn new(settings: &EngineSettings) -> Self {
        Self {
            open: false,
            pending_ui_scale: settings.ui_scale,
            active_tab: SettingsTab::Interface,
            capture_action: None,
        }
    }
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(6.0_f32);
    ui.label(egui::RichText::new(title).strong().size(15.0_f32));
    ui.add_space(2.0_f32);
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).weak().small());
}

pub fn show_settings_window(
    ctx: &egui::Context,
    state: &mut SettingsWindowState,
    settings: &mut EngineSettings,
    applied_ui_scale: &mut f32,
    status: &mut String,
) {
    if let Some(action_id) = state.capture_action.clone() {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.capture_action = None;
            *status = "Захват клавиши отменён".into();
        } else if let Some(combo) = crate::hotkeys::capture_combo(ctx) {
            settings.hotkeys.bindings.push(KeyBinding {
                action: action_id.clone(),
                combo: combo.clone(),
            });
            state.capture_action = None;
            *status = format!(
                "Назначено: {} → {}",
                crate::hotkeys::action_title(&action_id),
                combo
            );
        }
    }

    let mut open = state.open;
    egui::Window::new("Настройки движка")
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .default_width(780.0_f32)
        .default_height(540.0_f32)
        .min_width(660.0_f32)
        .show(ctx, |ui| {
            ui.set_min_width(740.0_f32);
            ui.set_min_height(480.0_f32);

            egui::TopBottomPanel::bottom("settings_footer").show_inside(ui, |ui| {
                ui.add_space(4.0_f32);
                ui.horizontal(|ui| {
                    if ui.button("Сохранить настройки").clicked() {
                        ferria_core::save_settings(settings);
                        *status = "Настройки движка сохранены".into();
                    }
                    if ui.button("Сбросить все настройки").clicked() {
                        *settings = EngineSettings::default();
                        state.pending_ui_scale = 1.0_f32;
                        *applied_ui_scale = 1.0_f32;
                        ferria_core::save_settings(settings);
                        *status = "Настройки сброшены к значениям по умолчанию".into();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("Ferria Engine v{}", ferria_core::ENGINE_VERSION));
                    });
                });
                ui.add_space(4.0_f32);
            });

            egui::SidePanel::left("settings_nav_panel")
                .resizable(false)
                .default_width(190.0_f32)
                .show_inside(ui, |ui| {
                    ui.add_space(8.0_f32);
                    ui.vertical(|ui| {
                        for tab in [
                            SettingsTab::Interface,
                            SettingsTab::Viewport,
                            SettingsTab::Render,
                            SettingsTab::Scripting,
                            SettingsTab::Hotkeys,
                            SettingsTab::System,
                        ] {
                            let selected = state.active_tab == tab;
                            let label = format!("  {}", tab.title());
                            if ui.add_sized(
                                [ui.available_width(), 28.0_f32],
                                egui::SelectableLabel::new(selected, label),
                            ).clicked() {
                                state.active_tab = tab;
                            }
                        }
                    });
                });

            egui::CentralPanel::default().show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("settings_content_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.heading(state.active_tab.title());
                        ui.separator();

                        match state.active_tab {
                            SettingsTab::Interface => {
                                section(ui, "Отображение");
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
                                hint(ui, "Применяется по кнопке, чтобы не ломать раскладку во время работы.");
                                ui.add_space(6.0_f32);
                                ui.checkbox(&mut settings.dark_mode, "Тёмная тема (применяется сразу)");
                            }

                            SettingsTab::Viewport => {
                                section(ui, "Камера");
                                egui::Grid::new("vp_camera_grid")
                                    .num_columns(2)
                                    .spacing([16.0_f32, 8.0_f32])
                                    .show(ui, |ui| {
                                        ui.label("FOV 3D (°)");
                                        ui.add(egui::Slider::new(&mut settings.camera_fov, 30.0_f32..=90.0_f32));
                                        ui.end_row();
                                        ui.label("Чувствительность мыши");
                                        ui.add(egui::Slider::new(&mut settings.camera_sensitivity, 0.3_f32..=3.0_f32));
                                        ui.end_row();
                                    });
                                section(ui, "Сетка и оси");
                                ui.checkbox(&mut settings.show_grid, "Показывать сетку");
                                ui.checkbox(&mut settings.show_axes, "Показывать оси");
                                ui.horizontal(|ui| {
                                    ui.label("Размер сетки:");
                                    ui.add(egui::Slider::new(&mut settings.grid_extent, 2_u32..=40_u32));
                                });
                            }

                            SettingsTab::Render => {
                                section(ui, "Графический API (wgpu)");
                                ui.horizontal(|ui| {
                                    ui.label("Бэкенд:");
                                    egui::ComboBox::from_id_salt("settings_renderer")
                                        .selected_text(match settings.renderer {
                                            RendererBackend::OpenGl => "OpenGL (GLES/EGL)",
                                            RendererBackend::Vulkan => "Vulkan",
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(&mut settings.renderer, RendererBackend::OpenGl, "OpenGL (GLES/EGL)");
                                            ui.selectable_value(&mut settings.renderer, RendererBackend::Vulkan, "Vulkan");
                                        });
                                });
                                hint(ui, "Фактический бэкенд на старте задаётся переменной WGPU_BACKEND (gl / vulkan).");
                                hint(ui, "На гибридной графике NixOS (NVIDIA + AMD) надёжнее WGPU_BACKEND=gl.");
                            }

                            SettingsTab::Scripting => {
                                section(ui, "Язык скриптов по умолчанию");
                                egui::ComboBox::from_id_salt("settings_script_lang")
                                    .selected_text(match settings.script_language {
                                        ScriptLanguage::Lua => "Lua (LuaJIT)",
                                        ScriptLanguage::Rust => "Rust",
                                        ScriptLanguage::Cpp => "C / C++",
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut settings.script_language, ScriptLanguage::Lua, "Lua (LuaJIT)");
                                        ui.selectable_value(&mut settings.script_language, ScriptLanguage::Rust, "Rust");
                                        ui.selectable_value(&mut settings.script_language, ScriptLanguage::Cpp, "C / C++");
                                    });
                                section(ui, "Редактор кода по умолчанию");
                                egui::ComboBox::from_id_salt("settings_code_backend")
                                    .selected_text(match settings.code_editor {
                                        CodeEditorBackend::VsCode => "VS Code",
                                        CodeEditorBackend::Neovim => "Neovim",
                                        CodeEditorBackend::Helix => "Helix",
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut settings.code_editor, CodeEditorBackend::VsCode, "VS Code");
                                        ui.selectable_value(&mut settings.code_editor, CodeEditorBackend::Neovim, "Neovim");
                                        ui.selectable_value(&mut settings.code_editor, CodeEditorBackend::Helix, "Helix");
                                    });
                                hint(ui, "Редактор по умолчанию открывается кнопкой «Открыть в …» во вкладке «Код».");
                            }

                            SettingsTab::Hotkeys => {
                                if let Some(action_id) = state.capture_action.clone() {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(255, 190, 60),
                                        format!(
                                            "Нажмите сочетание клавиш для «{}»… (Esc — отмена)",
                                            crate::hotkeys::action_title(&action_id)
                                        ),
                                    );
                                    ui.separator();
                                }

                                ui.label("Нажмите «+» рядом с действием и введите сочетание клавиш. Можно добавить несколько сочетаний на одно действие.");
                                ui.add_space(8.0_f32);

                                let mut remove_indices: Vec<usize> = Vec::new();
                                let mut start_capture: Option<String> = None;
                                let mut reset_hotkeys = false;
                                let bindings = settings.hotkeys.bindings.clone();

                                egui::Grid::new("hk_actions_grid")
                                    .num_columns(2)
                                    .spacing([12.0_f32, 6.0_f32])
                                    .striped(true)
                                    .show(ui, |ui| {
                                        for (action_id, title) in crate::hotkeys::ACTIONS {
                                            ui.label(*title);
                                            ui.horizontal_wrapped(|ui| {
                                                let mut any = false;
                                                for (idx, b) in bindings.iter().enumerate() {
                                                    if b.action != *action_id { continue; }
                                                    any = true;
                                                    ui.label(
                                                        egui::RichText::new(&b.combo)
                                                            .monospace()
                                                            .background_color(egui::Color32::from_rgb(45, 50, 58)),
                                                    );
                                                    if ui.small_button("x").on_hover_text("Удалить сочетание").clicked() {
                                                        remove_indices.push(idx);
                                                    }
                                                    ui.add_space(4.0_f32);
                                                }
                                                if !any { ui.weak("не назначено"); }
                                                if ui.small_button("+").on_hover_text("Назначить сочетание").clicked() {
                                                    start_capture = Some((*action_id).to_string());
                                                }
                                            });
                                            ui.end_row();
                                        }
                                    });

                                if let Some(a) = start_capture {
                                    state.capture_action = Some(a);
                                    *status = "Ожидание нажатия клавиш…".into();
                                }

                                remove_indices.sort();
                                remove_indices.dedup();
                                for i in remove_indices.into_iter().rev() {
                                    if i < settings.hotkeys.bindings.len() {
                                        settings.hotkeys.bindings.remove(i);
                                    }
                                }

                                ui.add_space(8.0_f32);
                                if ui.button("Сбросить горячие клавиши").clicked() {
                                    reset_hotkeys = true;
                                }
                                if reset_hotkeys {
                                    settings.hotkeys = HotkeySettings::default();
                                    *status = "Горячие клавиши сброшены".into();
                                }

                                ui.add_space(10.0_f32);
                                section(ui, "Мышь и стандартные комбинации (справочно)");
                                egui::Grid::new("hk_mouse_grid")
                                    .num_columns(2)
                                    .spacing([16.0_f32, 4.0_f32])
                                    .show(ui, |ui| {
                                        ui.label("ЛКМ"); ui.label("Выбор объекта / работа с гизмо"); ui.end_row();
                                        ui.label("ПКМ"); ui.label("Орбита камеры (3D) / панорама (2D)"); ui.end_row();
                                        ui.label("СКМ / Shift+ПКМ"); ui.label("Панорама камеры"); ui.end_row();
                                        ui.label("Колесо"); ui.label("Зум камеры"); ui.end_row();
                                        ui.label("Ctrl + C / V"); ui.label("Копировать / вставить объект в сцене"); ui.end_row();
                                        ui.label("Ctrl + Z / Shift+Z"); ui.label("Отменить / повторить"); ui.end_row();
                                        ui.label("Ctrl + S"); ui.label("Сохранить проект"); ui.end_row();
                                    });
                            }

                            SettingsTab::System => {
                                section(ui, "О движке");
                                egui::Grid::new("sys_info_grid")
                                    .num_columns(2)
                                    .spacing([16.0_f32, 6.0_f32])
                                    .show(ui, |ui| {
                                        ui.label("Версия:");
                                        ui.label(ferria_core::ENGINE_VERSION);
                                        ui.end_row();
                                        ui.label("Конфиг:");
                                        ui.monospace(ferria_core::settings_path().display().to_string());
                                        ui.end_row();
                                    });
                                section(ui, "Сброс");
                                hint(ui, "Полный сброс также доступен кнопкой внизу окна.");
                            }
                        }
                    });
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
        .default_width(440.0_f32)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Имя:");
                ui.text_edit_singleline(&mut project.name);
            });
            ui.horizontal(|ui| {
                ui.label("Язык:");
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
                ui.label("Рендерер:");
                egui::ComboBox::from_id_salt("project_renderer")
                    .selected_text(match project.renderer.as_str() {
                        "vulkan" => "Vulkan",
                        _ => "OpenGL",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut project.renderer, "opengl".into(), "OpenGL");
                        ui.selectable_value(&mut project.renderer, "vulkan".into(), "Vulkan");
                    });
            });
            ui.weak("Рендерер применяется при следующем запуске движка.");
            ui.label(format!(
                "Размерность: {}",
                if project.dimension == "2d" { "2D" } else { "3D" }
            ));
            ui.label(format!("Путь: {}", project.path.display()));
            ui.separator();
            if ui.button("Сохранить настройки проекта").clicked() {
                match ferria_project::save_project(project) {
                    Ok(()) => {
                        ferria_project::add_to_recent(project.clone());
                        *status = "Настройки проекта сохранены".into();
                    }
                    Err(e) => *status = format!("Ошибка: {e}"),
                }
            }
        });
    state.open = open;
}
