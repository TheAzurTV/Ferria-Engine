//! Вкладка кода: скрипты проекта, языки, LuaJIT, resizable-консоль.

use eframe::egui;
use ferria_core::{CodeEditorBackend, EngineSettings, ScriptLanguage};
use ferria_scripting::LuaRuntime;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct CodeState {
    pub open_file: Option<PathBuf>,
    pub buffer: String,
    pub saved_buffer: String,
    pub console_logs: Vec<String>,
    pub lua: Option<LuaRuntime>,
    pub language_filter: String,
}

impl CodeState {
    pub fn new(project_root: &Path) -> Self {
        let mut state = Self {
            open_file: None, buffer: String::new(), saved_buffer: String::new(),
            console_logs: Vec::new(), lua: LuaRuntime::new().ok(), language_filter: "all".into(),
        };
        let mut files = Vec::new();
        collect_files(&project_root.join("scripts"), &mut files);
        files.sort();
        if let Some(first) = files.first() { state.load_file(first); }
        state
    }

    pub fn load_file(&mut self, path: &Path) {
        match fs::read_to_string(path) {
            Ok(text) => {
                self.buffer = text.clone();
                self.saved_buffer = text;
                self.open_file = Some(path.to_path_buf());
            }
            Err(e) => self.console_logs.push(format!("Ошибка чтения {}: {e}", path.display())),
        }
    }

    pub fn is_dirty(&self) -> bool { self.buffer != self.saved_buffer }

    pub fn save(&mut self) -> Result<(), String> {
        let path = self.open_file.as_ref().ok_or_else(|| "Файл не выбран".to_string())?;
        fs::write(path, &self.buffer).map_err(|e| format!("Ошибка записи: {e}"))?;
        self.saved_buffer = self.buffer.clone();
        Ok(())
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
            CodeEditorBackend::BuiltIn => return Ok(()),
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
    match l { "lua" => "LUA", "rust" => "RS", "cpp" => "C/C++", "json" => "JSON", "text" => "TXT", _ => "FILE" }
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

pub fn render_code_tab(
    ui: &mut egui::Ui,
    project_root: &Path,
    code: &mut CodeState,
    settings: &EngineSettings,
    status: &mut String,
) {
    let scripts_dir = project_root.join("scripts");
    let _ = fs::create_dir_all(&scripts_dir);

    egui::SidePanel::left("code_scripts_panel")
        .resizable(true)
        .default_width(230.0_f32)
        .show_inside(ui, |ui| {
            ui.heading("Скрипты проекта");
            ui.add_space(4.0_f32);
            ui.horizontal(|ui| {
                ui.label("Фильтр:");
                egui::ComboBox::from_id_salt("code_lang_filter")
                    .selected_text(match code.language_filter.as_str() {
                        "lua" => "Lua", "rust" => "Rust", "cpp" => "C/C++", _ => "Все",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut code.language_filter, "all".into(), "Все");
                        ui.selectable_value(&mut code.language_filter, "lua".into(), "Lua");
                        ui.selectable_value(&mut code.language_filter, "rust".into(), "Rust");
                        ui.selectable_value(&mut code.language_filter, "cpp".into(), "C/C++");
                    });
            });
            ui.horizontal(|ui| {
                if ui.button("+ Новый").clicked() {
                    let (ext, template) = match settings.script_language {
                        ScriptLanguage::Lua => ("lua", "print(\"Hello from Ferria Engine (LuaJIT)!\")\n"),
                        ScriptLanguage::Rust => ("rs", "fn main() {\n    println!(\"Hello from Ferria Engine (Rust)!\");\n}\n"),
                        ScriptLanguage::Cpp => ("cpp", "#include <cstdio>\nint main() {\n    printf(\"Hello from Ferria Engine (C/C++)!\\n\");\n    return 0;\n}\n"),
                    };
                    let mut path = scripts_dir.join(format!("script.{ext}"));
                    let mut i = 1;
                    while path.exists() { path = scripts_dir.join(format!("script_{i}.{ext}")); i += 1; }
                    match fs::write(&path, template) {
                        Ok(()) => { *status = format!("Создан {}", path.display()); code.load_file(&path); }
                        Err(e) => *status = format!("Ошибка создания файла: {e}"),
                    }
                }
                ui.label(format!("язык: {}", match settings.script_language {
                    ScriptLanguage::Lua => "Lua", ScriptLanguage::Rust => "Rust", ScriptLanguage::Cpp => "C/C++",
                }));
            });
            ui.separator();

            let mut files = Vec::new();
            collect_files(&scripts_dir, &mut files);
            files.sort();
            let filter = code.language_filter.clone();
            egui::ScrollArea::vertical().id_salt("code_scripts_scroll").show(ui, |ui| {
                for path in files {
                    let lang = lang_of(&path);
                    if filter != "all" && lang != filter { continue; }
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let selected = code.open_file.as_ref() == Some(&path);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(lang_label(lang)).monospace().color(lang_color(lang)));
                        if ui.selectable_label(selected, format!("{name}")).clicked() {
                            code.load_file(&path);
                            *status = format!("Открыт файл: {}", path.display());
                        }
                    });
                }
            });
        });

    egui::TopBottomPanel::bottom("code_console_panel")
        .resizable(true)
        .default_height(140.0_f32)
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Консоль / вывод скрипта");
                if ui.button("Очистить").clicked() { code.console_logs.clear(); }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("code_console_scroll")
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in &code.console_logs { ui.monospace(line); }
                });
        });

    egui::CentralPanel::default().show_inside(ui, |ui| {
        let lang = code.open_file.as_deref().map(lang_of).unwrap_or("other");
        ui.horizontal(|ui| {
            let fname = code.open_file.as_ref().and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "<файл не выбран>".into());
            ui.strong(format!("{}{}", fname, if code.is_dirty() { " *" } else { "" }));
            ui.label(egui::RichText::new(lang_label(lang)).monospace().color(lang_color(lang)));
            ui.separator();
            if ui.button("Сохранить").clicked() {
                match code.save() { Ok(()) => *status = "Файл сохранён".into(), Err(e) => *status = e }
            }
            if ui.button("Перечитать").clicked() {
                if let Some(p) = code.open_file.clone() { code.load_file(&p); *status = "Файл перечитан".into(); }
            }
            let can_run = lang == "lua";
            let run_btn = ui.add_enabled(can_run, egui::Button::new("▶ Запустить (LuaJIT)"));
            if run_btn.on_hover_text("Запуск пока поддерживается только для LuaJIT").clicked() {
                match code.run_lua() { Ok(()) => *status = "LuaJIT скрипт выполнен".into(), Err(e) => *status = e }
            }
            ui.separator();
            if settings.code_editor != CodeEditorBackend::BuiltIn
                && ui.button("Открыть во внешнем редакторе").clicked()
            {
                match code.launch_external(settings.code_editor) {
                    Ok(()) => *status = "Внешний редактор запущен".into(),
                    Err(e) => *status = e,
                }
            }
        });
        ui.separator();

        let interactive = settings.code_editor == CodeEditorBackend::BuiltIn;
        egui::ScrollArea::both()
            .id_salt("code_editor_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut te = egui::TextEdit::multiline(&mut code.buffer)
                    .code_editor().desired_width(f32::INFINITY).desired_rows(24);
                if !interactive { te = te.interactive(false); }
                ui.add(te);
            });
        if !interactive {
            ui.weak("Выбран внешний редактор — нажми «Открыть во внешнем редакторе».");
        }
    });
}
