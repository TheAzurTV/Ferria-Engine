//! Вкладка файлов: история (<- ->), inline-переименование, мультивыделение Ctrl+клик,
//! компактные строки (ПКМ по пустому месту работает), файловый Undo (Ctrl+Z).

use eframe::egui::{self, Color32, FontId};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub struct RenameState {
    pub path: PathBuf,
    pub text: String,
    pub focus_set: bool,
}

enum FileOp {
    Create(PathBuf),
    Delete(Vec<(PathBuf, Option<Vec<u8>>)>),
    Rename { from: PathBuf, to: PathBuf },
}

pub struct FilesState {
    pub current_dir: PathBuf,
    pub selected: HashSet<PathBuf>,
    pub confirm_delete: Option<Vec<PathBuf>>,
    pub search: String,
    pub rename: Option<RenameState>,
    pub back_stack: Vec<PathBuf>,
    pub forward_stack: Vec<PathBuf>,
    undo_stack: Vec<FileOp>,
}

impl FilesState {
    pub fn new(root: &Path) -> Self {
        Self {
            current_dir: root.to_path_buf(),
            selected: HashSet::new(),
            confirm_delete: None,
            search: String::new(),
            rename: None,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            undo_stack: Vec::new(),
        }
    }

    fn navigate_to(&mut self, path: PathBuf) {
        if path == self.current_dir { return; }
        let old = std::mem::replace(&mut self.current_dir, path);
        self.back_stack.push(old);
        self.forward_stack.clear();
        self.selected.clear();
    }

    fn go_back(&mut self) {
        if let Some(prev) = self.back_stack.pop() {
            let old = std::mem::replace(&mut self.current_dir, prev);
            self.forward_stack.push(old);
            self.selected.clear();
        }
    }

    fn go_forward(&mut self) {
        if let Some(next) = self.forward_stack.pop() {
            let old = std::mem::replace(&mut self.current_dir, next);
            self.back_stack.push(old);
            self.selected.clear();
        }
    }

    fn push_undo(&mut self, op: FileOp) {
        self.undo_stack.push(op);
        if self.undo_stack.len() > 100 {
            self.undo_stack.remove(0);
        }
    }

    // Отмена последней файловой операции
    pub fn undo(&mut self, status: &mut String) -> bool {
        let Some(op) = self.undo_stack.pop() else {
            *status = "В файлах нечего отменять".into();
            return false;
        };
        let res: Result<(), String> = match op {
            FileOp::Create(p) => {
                if p.exists() {
                    if p.is_dir() {
                        fs::remove_dir_all(&p).map_err(|e| e.to_string())
                    } else {
                        fs::remove_file(&p).map_err(|e| e.to_string())
                    }
                } else { Ok(()) }
            }
            FileOp::Delete(entries) => restore_snapshot(&entries),
            FileOp::Rename { from, to } => {
                if to.exists() && !from.exists() {
                    fs::rename(&to, &from).map_err(|e| e.to_string())
                } else { Ok(()) }
            }
        };
        match res {
            Ok(()) => {
                self.selected.clear();
                *status = "Файловая операция отменена".into();
                true
            }
            Err(e) => {
                *status = format!("Не удалось отменить: {e}");
                false
            }
        }
    }
}

fn collect_snapshot(path: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    fn rec(p: &Path, out: &mut Vec<(PathBuf, Option<Vec<u8>>)>) {
        if p.is_dir() {
            out.push((p.to_path_buf(), None));
            if let Ok(rd) = fs::read_dir(p) {
                let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
                entries.sort();
                for c in entries { rec(&c, out); }
            }
        } else {
            let data = fs::read(p).unwrap_or_default();
            out.push((p.to_path_buf(), Some(data)));
        }
    }
    let mut out = Vec::new();
    rec(path, &mut out);
    out
}

fn restore_snapshot(entries: &[(PathBuf, Option<Vec<u8>>)]) -> Result<(), String> {
    for (p, data) in entries {
        if data.is_none() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
    }
    for (p, data) in entries {
        if let Some(bytes) = data {
            if let Some(parent) = p.parent() { let _ = fs::create_dir_all(parent); }
            fs::write(p, bytes).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

enum FileAction {
    OpenInCode(PathBuf),
    EnterDir(PathBuf),
    Delete(Vec<PathBuf>),
    StartRename(PathBuf),
}

fn create_new(files: &mut FilesState, status: &mut String, kind: &str) {
    let mut path = match kind {
        "dir" => {
            let mut p = files.current_dir.join("NewFolder");
            let mut i = 1;
            while p.exists() {
                p = files.current_dir.join(format!("NewFolder_{i}"));
                i += 1;
            }
            match fs::create_dir_all(&p) {
                Ok(()) => {
                    files.push_undo(FileOp::Create(p.clone()));
                    *status = format!("Создана папка {}", p.display());
                }
                Err(e) => *status = format!("Ошибка: {e}"),
            }
            return;
        }
        "lua" => files.current_dir.join("script.lua"),
        "rs" | "rust" => files.current_dir.join("script.rs"),
        "cpp" => files.current_dir.join("script.cpp"),
        _ => files.current_dir.join("untitled.txt"),
    };
    let mut i = 1;
    let stem = path.clone();
    while path.exists() {
        let parent = stem.parent().unwrap_or(&files.current_dir).to_path_buf();
        let name = stem.file_name().unwrap_or_default().to_string_lossy().to_string();
        let (base, ext) = match name.rsplit_once('.') {
            Some((b, e)) => (b.to_string(), format!(".{e}")),
            None => (name.clone(), String::new()),
        };
        path = parent.join(format!("{base}_{i}{ext}"));
        i += 1;
    }
    let template = match kind {
        "lua" => "print(\"Hello from Ferria Engine (LuaJIT)!\")\n",
        "rs" | "rust" => "fn main() {\n    println!(\"Hello from Ferria Engine (Rust)!\");\n}\n",
        "cpp" => "#include <cstdio>\nint main() {\n    printf(\"Hello from Ferria Engine (C/C++)!\\n\");\n    return 0;\n}\n",
        _ => "",
    };
    match fs::write(&path, template) {
        Ok(()) => {
            files.push_undo(FileOp::Create(path.clone()));
            *status = format!("Создан {}", path.display());
            files.selected.clear();
            files.selected.insert(path);
        }
        Err(e) => *status = format!("Ошибка: {e}"),
    }
}

fn create_menu_items(ui: &mut egui::Ui, files: &mut FilesState, status: &mut String) {
    if ui.button("Папка").clicked() {
        create_new(files, status, "dir");
        ui.close_menu();
    }
    ui.separator();
    if ui.button("Скрипт Lua").clicked() {
        create_new(files, status, "lua");
        ui.close_menu();
    }
    if ui.button("Скрипт Rust").clicked() {
        create_new(files, status, "rs");
        ui.close_menu();
    }
    if ui.button("Скрипт C / C++").clicked() {
        create_new(files, status, "cpp");
        ui.close_menu();
    }
    ui.separator();
    if ui.button("Текстовый файл").clicked() {
        create_new(files, status, "txt");
        ui.close_menu();
    }
}

// Строка занимает только ширину контента — справа остаётся пустое место для ПКМ
fn paint_row(
    ui: &mut egui::Ui,
    badge: (&str, Color32),
    text: &str,
    selected: bool,
) -> egui::Response {
    let row_h = 22.0;
    let bgal = ui
        .painter()
        .layout_no_wrap(badge.0.to_string(), FontId::monospace(11.0), badge.1);
    let tgal = ui
        .painter()
        .layout_no_wrap(text.to_string(), FontId::proportional(13.0), ui.visuals().text_color());
    let width = 6.0 + bgal.size().x + 8.0 + tgal.size().x + 8.0;

    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, row_h), egui::Sense::click());

    let bg = if selected {
        ui.visuals().selection.bg_fill
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 2.0, bg);

    let mut x = rect.left() + 6.0;
    ui.painter().galley(
        egui::pos2(x, rect.center().y - bgal.size().y * 0.5),
        bgal.clone(),
        badge.1,
    );
    x += bgal.size().x + 8.0;
    let tcol = if selected {
        ui.visuals().selection.stroke.color
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.fg_stroke.color
    } else {
        ui.visuals().text_color()
    };
    ui.painter().galley(
        egui::pos2(x, rect.center().y - tgal.size().y * 0.5),
        tgal.clone(),
        tcol,
    );

    resp
}

fn delete_paths(paths: &[PathBuf], files: &mut FilesState, status: &mut String) {
    let mut all_entries = Vec::new();
    let mut removed_any = false;
    for p in paths {
        let snap = collect_snapshot(p);
        let res = if p.is_dir() {
            fs::remove_dir_all(p)
        } else {
            fs::remove_file(p)
        };
        match res {
            Ok(()) => {
                all_entries.extend(snap);
                removed_any = true;
            }
            Err(e) => {
                *status = format!("Ошибка удаления {}: {e}", p.display());
            }
        }
    }
    if removed_any {
        files.push_undo(FileOp::Delete(all_entries));
        *status = format!("Удалено: {}", paths.len());
        files.selected.clear();
    }
}

pub fn render_files_tab(
    ui: &mut egui::Ui,
    project_root: &Path,
    files: &mut FilesState,
    code: &mut super::code::CodeState,
    status: &mut String,
    open_in_code_requested: &mut bool,
) {
    // Верхняя панель
    ui.horizontal(|ui| {
        let back_enabled = !files.back_stack.is_empty();
        let fwd_enabled = !files.forward_stack.is_empty();

        if ui.add_enabled(back_enabled, egui::Button::new("<")).on_hover_text("Назад").clicked() {
            files.go_back();
        }
        if ui.add_enabled(fwd_enabled, egui::Button::new(">")).on_hover_text("Вперёд").clicked() {
            files.go_forward();
        }
        if ui.button("^").on_hover_text("На уровень выше").clicked() {
            if let Some(p) = files.current_dir.parent() {
                if p.starts_with(project_root) {
                    files.navigate_to(p.to_path_buf());
                }
            }
        }
        if ui.button("Проект").clicked() {
            files.navigate_to(project_root.to_path_buf());
        }
        ui.separator();

        let rel = files.current_dir.strip_prefix(project_root).unwrap_or(&files.current_dir);
        ui.weak(format!("/{}", rel.display()));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button("+ Создать", |ui| {
                create_menu_items(ui, files, status);
            });
        });
    });

    ui.horizontal(|ui| {
        ui.label("Поиск:");
        ui.add(egui::TextEdit::singleline(&mut files.search).hint_text("имя...").desired_width(180.0_f32));
        if !files.search.is_empty() && ui.button("Очистить").clicked() {
            files.search.clear();
        }
    });

    if let Some(list) = files.confirm_delete.clone() {
        let label = if list.len() == 1 {
            format!("Удалить {}?", list[0].display())
        } else {
            format!("Удалить {} элементов?", list.len())
        };
        ui.colored_label(Color32::from_rgb(240, 120, 100), label);
        ui.horizontal(|ui| {
            if ui.button("Да, удалить").clicked() {
                delete_paths(&list, files, status);
                files.confirm_delete = None;
            }
            if ui.button("Отмена").clicked() {
                files.confirm_delete = None;
            }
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
    let mut rename_commit: Option<(PathBuf, String)> = None;
    let mut rename_cancel = false;

    egui::ScrollArea::vertical()
        .id_salt("files_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Папки
            for dir in &dirs {
                let name = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
                let is_renaming = files.rename.as_ref().map(|r| r.path == *dir).unwrap_or(false);

                if is_renaming {
                    let rename = files.rename.as_mut().unwrap();
                    let full_width = ui.available_width().max(80.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("DIR").monospace().color(Color32::from_gray(140)));
                        let resp = ui.add(egui::TextEdit::singleline(&mut rename.text).desired_width(full_width - 70.0));
                        if !rename.focus_set {
                            resp.request_focus();
                            rename.focus_set = true;
                        }
                        if resp.lost_focus() {
                            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                rename_commit = Some((rename.path.clone(), rename.text.clone()));
                            } else {
                                rename_cancel = true;
                            }
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            rename_cancel = true;
                        }
                    });
                    continue;
                }

                let selected = files.selected.contains(dir);
                let resp = paint_row(ui, ("DIR", Color32::from_gray(140)), &name, selected);
                let ctrl = ui.input(|i| i.modifiers.command);
                if resp.clicked() {
                    if ctrl {
                        if !files.selected.remove(dir) {
                            files.selected.insert(dir.clone());
                        }
                    } else {
                        // Без Ctrl: по папке — сразу вход
                        action = Some(FileAction::EnterDir(dir.clone()));
                    }
                }
                resp.context_menu(|ui| {
                    if ui.button("Войти").clicked() {
                        action = Some(FileAction::EnterDir(dir.clone()));
                        ui.close_menu();
                    }
                    if ui.button("Переименовать").clicked() {
                        action = Some(FileAction::StartRename(dir.clone()));
                        ui.close_menu();
                    }
                    if ui.button("Удалить").clicked() {
                        let to_remove: Vec<PathBuf> = if files.selected.contains(dir) && files.selected.len() > 1 {
                            files.selected.iter().cloned().collect()
                        } else {
                            vec![dir.clone()]
                        };
                        action = Some(FileAction::Delete(to_remove));
                        ui.close_menu();
                    }
                });
            }

            // Файлы
            for file in &regular {
                let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
                let lang = super::code::lang_of(file);
                let badge_col = super::code::lang_color(lang);
                let badge_text = super::code::lang_label(lang);

                let is_renaming = files.rename.as_ref().map(|r| r.path == *file).unwrap_or(false);

                if is_renaming {
                    let rename = files.rename.as_mut().unwrap();
                    let full_width = ui.available_width().max(90.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(badge_text).monospace().color(badge_col));
                        let resp = ui.add(egui::TextEdit::singleline(&mut rename.text).desired_width(full_width - 90.0));
                        if !rename.focus_set {
                            resp.request_focus();
                            rename.focus_set = true;
                        }
                        if resp.lost_focus() {
                            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                rename_commit = Some((rename.path.clone(), rename.text.clone()));
                            } else {
                                rename_cancel = true;
                            }
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            rename_cancel = true;
                        }
                    });
                    continue;
                }

                let selected = files.selected.contains(file);
                let resp = paint_row(ui, (badge_text, badge_col), &name, selected);
                let ctrl = ui.input(|i| i.modifiers.command);
                if resp.clicked() {
                    if ctrl {
                        if !files.selected.remove(file) {
                            files.selected.insert(file.clone());
                        }
                    } else {
                        files.selected.clear();
                        files.selected.insert(file.clone());
                    }
                }
                if resp.double_clicked() && !ctrl {
                    action = Some(FileAction::OpenInCode(file.clone()));
                }
                resp.context_menu(|ui| {
                    if ui.button("Открыть в коде").clicked() {
                        action = Some(FileAction::OpenInCode(file.clone()));
                        ui.close_menu();
                    }
                    if ui.button("Переименовать").clicked() {
                        action = Some(FileAction::StartRename(file.clone()));
                        ui.close_menu();
                    }
                    if ui.button("Удалить").clicked() {
                        let to_remove: Vec<PathBuf> = if files.selected.contains(file) && files.selected.len() > 1 {
                            files.selected.iter().cloned().collect()
                        } else {
                            vec![file.clone()]
                        };
                        action = Some(FileAction::Delete(to_remove));
                        ui.close_menu();
                    }
                });
            }

            // Пустое пространство: клик — сброс выделения, ПКМ — меню создания
            let leftover = ui.available_rect_before_wrap();
            if leftover.height() > 10.0 {
                let resp = ui.allocate_rect(leftover, egui::Sense::click());
                if resp.clicked() {
                    files.selected.clear();
                }
                resp.context_menu(|ui| {
                    create_menu_items(ui, files, status);
                });
            }
        });

    // Применение inline-переименования
    if let Some((path, new_name)) = rename_commit {
        let trimmed = new_name.trim();
        if !trimmed.is_empty() {
            let target = path.with_file_name(trimmed);
            if target != path {
                match fs::rename(&path, &target) {
                    Ok(()) => {
                        files.push_undo(FileOp::Rename { from: path.clone(), to: target.clone() });
                        *status = format!("Переименовано в {}", target.display());
                    }
                    Err(e) => *status = format!("Ошибка переименования: {e}"),
                }
            }
        }
        files.rename = None;
    }
    if rename_cancel {
        files.rename = None;
    }

    if let Some(a) = action {
        match a {
            FileAction::OpenInCode(p) => {
                if p.is_file() {
                    code.load_file(&p);
                    files.selected.clear();
                    files.selected.insert(p);
                    *open_in_code_requested = true;
                }
            }
            FileAction::EnterDir(p) => files.navigate_to(p),
            FileAction::Delete(list) => files.confirm_delete = Some(list),
            FileAction::StartRename(p) => {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                files.rename = Some(RenameState {
                    path: p,
                    text: name,
                    focus_set: false,
                });
            }
        }
    }
}
