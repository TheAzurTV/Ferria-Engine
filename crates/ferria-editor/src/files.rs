//! Вкладка файлов проекта: поиск, создание, переименование, удаление.

use eframe::egui;
use std::fs;
use std::path::{Path, PathBuf};

pub struct FilesState {
    pub current_dir: PathBuf,
    pub selected: Option<PathBuf>,
    pub confirm_delete: Option<PathBuf>,
    pub search: String,
    pub rename: Option<(PathBuf, String)>,
}
impl FilesState {
    pub fn new(root: &Path) -> Self {
        Self {
            current_dir: root.to_path_buf(), selected: None, confirm_delete: None,
            search: String::new(), rename: None,
        }
    }
}

enum FileAction {
    OpenInCode(PathBuf),
    EnterDir(PathBuf),
    Delete(PathBuf),
    StartRename(PathBuf),
}

pub fn render_files_tab(
    ui: &mut egui::Ui,
    project_root: &Path,
    files: &mut FilesState,
    code: &mut super::code::CodeState,
    status: &mut String,
    open_in_code_requested: &mut bool,
) {
    ui.horizontal(|ui| {
        if ui.button("Проект").clicked() { files.current_dir = project_root.to_path_buf(); files.selected = None; }
        if ui.button("↑ Вверх").clicked() {
            if let Some(p) = files.current_dir.parent() {
                if p.starts_with(project_root) { files.current_dir = p.to_path_buf(); files.selected = None; }
            }
        }
        ui.separator();
        let rel = files.current_dir.strip_prefix(project_root).unwrap_or(&files.current_dir);
        ui.weak(format!("/{}", rel.display()));
    });

    ui.horizontal(|ui| {
        ui.label("Поиск:");
        ui.add(egui::TextEdit::singleline(&mut files.search).hint_text("имя...").desired_width(160.0_f32));
        if ui.button("Очистить").clicked() { files.search.clear(); }
        ui.separator();
        if ui.button("+ Папка").clicked() {
            let mut path = files.current_dir.join("NewFolder");
            let mut i = 1;
            while path.exists() { path = files.current_dir.join(format!("NewFolder_{i}")); i += 1; }
            match fs::create_dir_all(&path) {
                Ok(()) => *status = format!("Создана папка {}", path.display()),
                Err(e) => *status = format!("Ошибка: {e}"),
            }
        }
        if ui.button("+ Lua").clicked() { create_script(files, status, "lua"); }
        if ui.button("+ Rust").clicked() { create_script(files, status, "rs"); }
        if ui.button("+ C/C++").clicked() { create_script(files, status, "cpp"); }
        if ui.button("+ Текст").clicked() {
            let mut path = files.current_dir.join("untitled.txt");
            let mut i = 1;
            while path.exists() { path = files.current_dir.join(format!("untitled_{i}.txt")); i += 1; }
            match fs::write(&path, "") {
                Ok(()) => *status = format!("Создан {}", path.display()),
                Err(e) => *status = format!("Ошибка: {e}"),
            }
        }
    });

    if let Some((path, mut new_name)) = files.rename.take() {
        let mut keep = true;
        let mut apply = false;
        ui.group(|ui| {
            ui.label(format!("Переименовать: {}", path.file_name().unwrap_or_default().to_string_lossy()));
            ui.text_edit_singleline(&mut new_name);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() { apply = true; keep = false; }
                if ui.button("Отмена").clicked() { keep = false; }
            });
        });
        if apply && !new_name.trim().is_empty() {
            let target = path.with_file_name(new_name.trim());
            match fs::rename(&path, &target) {
                Ok(()) => *status = format!("Переименовано в {}", target.display()),
                Err(e) => *status = format!("Ошибка переименования: {e}"),
            }
        } else if keep {
            files.rename = Some((path, new_name));
        }
    }

    if let Some(p) = files.confirm_delete.clone() {
        ui.colored_label(egui::Color32::from_rgb(240, 120, 100), format!("Удалить {}?", p.display()));
        ui.horizontal(|ui| {
            if ui.button("Да, удалить").clicked() {
                let res = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
                match res {
                    Ok(()) => *status = format!("Удалено: {}", p.display()),
                    Err(e) => *status = format!("Ошибка удаления: {e}"),
                }
                files.confirm_delete = None;
                files.selected = None;
            }
            if ui.button("Отмена").clicked() { files.confirm_delete = None; }
        });
    }

    ui.separator();

    let mut dirs = Vec::new();
    let mut regular = Vec::new();
    if let Ok(rd) = fs::read_dir(&files.current_dir) {
        for e in rd.flatten() {
            let p = e.path();
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            let q = files.search.trim().to_lowercase();
            if !q.is_empty() && !name.contains(&q) { continue; }
            if p.is_dir() { dirs.push(p); } else { regular.push(p); }
        }
    }
    dirs.sort();
    regular.sort();

    let mut action: Option<FileAction> = None;

    egui::ScrollArea::vertical().id_salt("files_scroll").auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("files_grid").num_columns(4).striped(true).spacing([16.0_f32, 6.0_f32]).show(ui, |ui| {
            ui.strong("Имя"); ui.strong("Тип"); ui.strong("Размер"); ui.strong("Действие");
            ui.end_row();

            for dir in &dirs {
                let name = dir.file_name().unwrap_or_default().to_string_lossy();
                let selected = files.selected.as_ref() == Some(dir);
                let resp = ui.selectable_label(selected, format!("[DIR] {name}"));
                if resp.clicked() { files.selected = Some(dir.clone()); }
                if resp.double_clicked() { action = Some(FileAction::EnterDir(dir.clone())); }
                resp.context_menu(|ui| {
                    if ui.button("Войти").clicked() { action = Some(FileAction::EnterDir(dir.clone())); }
                    if ui.button("Переименовать").clicked() { action = Some(FileAction::StartRename(dir.clone())); }
                    if ui.button("Удалить").clicked() { action = Some(FileAction::Delete(dir.clone())); }
                });
                ui.label("папка");
                ui.label("—");
                if ui.button("Войти").clicked() { action = Some(FileAction::EnterDir(dir.clone())); }
                ui.end_row();
            }

            for file in &regular {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                let lang = super::code::lang_of(file);
                let badge_col = super::code::lang_color(lang);
                let selected = files.selected.as_ref() == Some(file);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(super::code::lang_label(lang)).monospace().color(badge_col));
                    let resp = ui.selectable_label(selected, format!("{name}"));
                    if resp.clicked() { files.selected = Some(file.clone()); }
                    if resp.double_clicked() { action = Some(FileAction::OpenInCode(file.clone())); }
                    resp.context_menu(|ui| {
                        if ui.button("Открыть в коде").clicked() { action = Some(FileAction::OpenInCode(file.clone())); }
                        if ui.button("Переименовать").clicked() { action = Some(FileAction::StartRename(file.clone())); }
                        if ui.button("Удалить").clicked() { action = Some(FileAction::Delete(file.clone())); }
                    });
                });
                ui.label(lang);
                let size = fs::metadata(file).map(|m| m.len()).unwrap_or(0);
                ui.label(format_size(size));
                if ui.button("Открыть").clicked() { action = Some(FileAction::OpenInCode(file.clone())); }
                ui.end_row();
            }
        });
    });

    if let Some(a) = action {
        match a {
            FileAction::OpenInCode(p) => {
                if p.is_file() {
                    code.load_file(&p);
                    files.selected = Some(p);
                    *open_in_code_requested = true;
                }
            }
            FileAction::EnterDir(p) => { files.current_dir = p; files.selected = None; }
            FileAction::Delete(p) => { files.confirm_delete = Some(p); }
            FileAction::StartRename(p) => {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                files.rename = Some((p, name));
            }
        }
    }
}

fn create_script(files: &mut FilesState, status: &mut String, ext: &str) {
    let mut path = files.current_dir.join(format!("script.{ext}"));
    let mut i = 1;
    while path.exists() { path = files.current_dir.join(format!("script_{i}.{ext}")); i += 1; }
    let template = match ext {
        "lua" => "print(\"Hello from Ferria Engine (LuaJIT)!\")\n",
        "rs" => "fn main() {\n    println!(\"Hello from Ferria Engine (Rust)!\");\n}\n",
        _ => "#include <cstdio>\nint main() {\n    printf(\"Hello from Ferria Engine (C/C++)!\\n\");\n    return 0;\n}\n",
    };
    match fs::write(&path, template) {
        Ok(()) => *status = format!("Создан {}", path.display()),
        Err(e) => *status = format!("Ошибка: {e}"),
    }
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 { format!("{bytes} Б") }
    else if bytes < 1024 * 1024 { format!("{:.1} КБ", bytes as f64 / 1024.0) }
    else { format!("{:.1} МБ", bytes as f64 / (1024.0 * 1024.0)) }
}
