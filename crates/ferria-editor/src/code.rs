//! Вкладка кода: просмотр выбранного файла, запуск LuaJIT, открытие во внешнем редакторе.
//! Файл попадает сюда через «Файлы» → «Открыть в коде».

use eframe::egui;
use ferria_core::{CodeEditorBackend, EngineSettings};
use ferria_scripting::LuaRuntime;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct CodeState {
    pub open_file: Option<PathBuf>,
    pub buffer: String,
    pub console_logs: Vec<String>,
    pub lua: Option<LuaRuntime>,
    pub console_height: f32,
}

impl CodeState {
    pub fn new(_project_root: &Path) -> Self {
        Self {
            open_file: None,
            buffer: String::new(),
            console_logs: Vec::new(),
            lua: LuaRuntime::new().ok(),
            console_height: 140.0_f32,
        }
    }

    pub fn load_file(&mut self, path: &Path) {
        match fs::read_to_string(path) {
            Ok(text) => {
                self.buffer = text;
                self.open_file = Some(path.to_path_buf());
            }
            Err(e) => self.console_logs.push(format!("Ошибка чтения {}: {e}", path.display())),
        }
    }

    pub fn run_lua(&mut self) -> Result<(), String> {
        let Some(lua) = &self.lua else { return Err("LuaJIT рантайм не инициализирован".into()); };
        match lua.run(&self.buffer) {
            Ok(logs) => {
                self.console_logs.extend(logs);
                self.console_logs.push("Скрипт выполнен успешно (LuaJIT)".into());
                Ok(())
            }
            Err(e) => { self.console_logs.push(format!("Ошибка: {e}")); Err(e) }
        }
    }

    pub fn launch_external(&mut self, backend: CodeEditorBackend) -> Result<(), String> {
        let path = self.open_file.as_ref().ok_or_else(|| "Сначала откройте файл".to_string())?;
        let cmds: &[&str] = match backend {
            CodeEditorBackend::VsCode => &["code", "vscode", "codium"],
            CodeEditorBackend::Neovim => &["nvim"],
            CodeEditorBackend::Helix => &["hx"],
        };
        let mut last_err = String::new();
        for cmd in cmds {
            match Command::new(cmd).arg(path).spawn() {
                Ok(_) => return Ok(()),
                Err(e) => last_err = e.to_string(),
            }
        }
        Err(format!("Не удалось запустить внешний редактор: {last_err}"))
    }
}

pub fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return; };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() { collect_files(&p, out); } else { out.push(p); }
    }
}

pub fn lang_of(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "lua" => "lua",
        "rs" => "rust",
        "c" | "cpp" | "h" | "hpp" => "cpp",
        "json" | "toml" => "json",
        "md" | "txt" => "text",
        _ => "other",
    }
}

pub fn lang_label(l: &str) -> &'static str {
    match l {
        "lua" => "LUA",
        "rust" => "RS",
        "cpp" => "C/C++",
        "json" => "JSON",
        "text" => "TXT",
        _ => "FILE",
    }
}

pub fn lang_color(l: &str) -> egui::Color32 {
    match l {
        "lua" => egui::Color32::from_rgb(100, 160, 255),
        "rust" => egui::Color32::from_rgb(240, 140, 90),
        "cpp" => egui::Color32::from_rgb(150, 190, 255),
        "json" => egui::Color32::from_rgb(200, 200, 120),
        _ => egui::Color32::from_gray(160),
    }
}

fn editor_name(backend: CodeEditorBackend) -> &'static str {
    match backend {
        CodeEditorBackend::VsCode => "VS Code",
        CodeEditorBackend::Neovim => "Neovim",
        CodeEditorBackend::Helix => "Helix",
    }
}

pub fn render_code_tab(
    ui: &mut egui::Ui,
    _project_root: &Path,
    code: &mut CodeState,
    settings: &EngineSettings,
    status: &mut String,
) {
    // Консоль снизу: сохраняем её высоту между кадрами/вкладками
    let mut new_height = code.console_height;
    let console_resp = egui::TopBottomPanel::bottom("code_console_panel")
        .resizable(true)
        .default_height(code.console_height)
        .min_height(60.0_f32)
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Консоль / вывод скрипта");
                if ui.button("Очистить").clicked() { code.console_logs.clear(); }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("code_console_scroll")
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for line in &code.console_logs { ui.monospace(line); }
                });
        });
    let h = console_resp.response.rect.height();
    if h.is_finite() && h > 40.0_f32 {
        new_height = h;
    }
    code.console_height = new_height;

    egui::CentralPanel::default().show_inside(ui, |ui| {
        if code.open_file.is_none() {
            ui.add_space(20.0_f32);
            ui.weak("Файл не выбран.");
            ui.weak("Откройте его во вкладке «Файлы»: двойной клик или ПКМ → «Открыть в коде».");
            return;
        }

        let lang = code.open_file.as_deref().map(lang_of).unwrap_or("other");
        let ed_name = editor_name(settings.code_editor);

        ui.horizontal(|ui| {
            let fname = code.open_file.as_ref().and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "<файл не выбран>".into());
            ui.strong(fname);
            ui.label(egui::RichText::new(lang_label(lang)).monospace().color(lang_color(lang)));
            ui.separator();
            if ui.button("Перечитать").clicked() {
                if let Some(p) = code.open_file.clone() {
                    code.load_file(&p);
                    *status = "Файл перечитан".into();
                }
            }
            let can_run = lang == "lua";
            let run_btn = ui.add_enabled(can_run, egui::Button::new("▶ Запустить (LuaJIT)"));
            if run_btn.on_hover_text("Запуск поддерживается только для LuaJIT").clicked() {
                match code.run_lua() {
                    Ok(()) => *status = "LuaJIT скрипт выполнен".into(),
                    Err(e) => *status = e,
                }
            }
            ui.separator();
            if ui.button(format!("Открыть в {}", ed_name)).clicked() {
                match code.launch_external(settings.code_editor) {
                    Ok(()) => *status = format!("Запущен {}", ed_name),
                    Err(e) => *status = e,
                }
            }
        });
        ui.separator();

        egui::ScrollArea::both()
            .id_salt("code_editor_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut code.buffer)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(24)
                        .interactive(false),
                );
            });

        ui.weak(format!(
            "Только просмотр. Редактирование — во внешнем редакторе ({ed_name}); после сохранения нажми «Перечитать»."
        ));
    });
}
