//! Горячие клавиши: парсинг сочетаний, проверка нажатия, захват.

use eframe::egui;

#[derive(Debug, Clone, Copy)]
pub struct ParsedCombo {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: egui::Key,
}

// Список действий, доступных для переназначения
pub const ACTIONS: &[(&str, &str)] = &[
    ("gizmo.move", "Перемещение (Move)"),
    ("gizmo.rotate", "Вращение (Rotate)"),
    ("gizmo.scale", "Масштаб (Scale)"),
    ("view.grid", "Показать / скрыть сетку"),
    ("view.axes", "Показать / скрыть оси"),
    ("view.camera_reset", "Сброс камеры"),
    ("edit.undo", "Отменить (Undo)"),
    ("edit.redo", "Повторить (Redo)"),
    ("edit.copy", "Копировать"),
    ("edit.paste", "Вставить"),
    ("edit.duplicate", "Дублировать"),
    ("edit.delete", "Удалить выбранное"),
    ("file.save", "Сохранить проект"),
    ("ui.scale_up", "Увеличить масштаб UI"),
    ("ui.scale_down", "Уменьшить масштаб UI"),
    ("ui.scale_reset", "Сбросить масштаб UI"),
];

pub fn action_title(id: &str) -> &'static str {
    ACTIONS.iter().find(|(a, _)| *a == id).map(|(_, t)| *t).unwrap_or("Неизвестное действие")
}

pub fn key_from_str(s: &str) -> Option<egui::Key> {
    match s.trim().to_uppercase().as_str() {
        "A" => Some(egui::Key::A), "B" => Some(egui::Key::B), "C" => Some(egui::Key::C),
        "D" => Some(egui::Key::D), "E" => Some(egui::Key::E), "F" => Some(egui::Key::F),
        "G" => Some(egui::Key::G), "H" => Some(egui::Key::H), "I" => Some(egui::Key::I),
        "J" => Some(egui::Key::J), "K" => Some(egui::Key::K), "L" => Some(egui::Key::L),
        "M" => Some(egui::Key::M), "N" => Some(egui::Key::N), "O" => Some(egui::Key::O),
        "P" => Some(egui::Key::P), "Q" => Some(egui::Key::Q), "R" => Some(egui::Key::R),
        "S" => Some(egui::Key::S), "T" => Some(egui::Key::T), "U" => Some(egui::Key::U),
        "V" => Some(egui::Key::V), "W" => Some(egui::Key::W), "X" => Some(egui::Key::X),
        "Y" => Some(egui::Key::Y), "Z" => Some(egui::Key::Z),
        "0" => Some(egui::Key::Num0), "1" => Some(egui::Key::Num1), "2" => Some(egui::Key::Num2),
        "3" => Some(egui::Key::Num3), "4" => Some(egui::Key::Num4), "5" => Some(egui::Key::Num5),
        "6" => Some(egui::Key::Num6), "7" => Some(egui::Key::Num7), "8" => Some(egui::Key::Num8),
        "9" => Some(egui::Key::Num9),
        "DELETE" | "DEL" => Some(egui::Key::Delete),
        "HOME" => Some(egui::Key::Home),
        "SPACE" => Some(egui::Key::Space),
        "ENTER" | "RETURN" => Some(egui::Key::Enter),
        "TAB" => Some(egui::Key::Tab),
        "ESC" | "ESCAPE" => Some(egui::Key::Escape),
        "BACKSPACE" => Some(egui::Key::Backspace),
        "UP" => Some(egui::Key::ArrowUp),
        "DOWN" => Some(egui::Key::ArrowDown),
        "LEFT" => Some(egui::Key::ArrowLeft),
        "RIGHT" => Some(egui::Key::ArrowRight),
        _ => None,
    }
}

pub fn key_to_name(key: egui::Key) -> Option<&'static str> {
    Some(match key {
        egui::Key::A => "A", egui::Key::B => "B", egui::Key::C => "C", egui::Key::D => "D",
        egui::Key::E => "E", egui::Key::F => "F", egui::Key::G => "G", egui::Key::H => "H",
        egui::Key::I => "I", egui::Key::J => "J", egui::Key::K => "K", egui::Key::L => "L",
        egui::Key::M => "M", egui::Key::N => "N", egui::Key::O => "O", egui::Key::P => "P",
        egui::Key::Q => "Q", egui::Key::R => "R", egui::Key::S => "S", egui::Key::T => "T",
        egui::Key::U => "U", egui::Key::V => "V", egui::Key::W => "W", egui::Key::X => "X",
        egui::Key::Y => "Y", egui::Key::Z => "Z",
        egui::Key::Num0 => "0", egui::Key::Num1 => "1", egui::Key::Num2 => "2",
        egui::Key::Num3 => "3", egui::Key::Num4 => "4", egui::Key::Num5 => "5",
        egui::Key::Num6 => "6", egui::Key::Num7 => "7", egui::Key::Num8 => "8",
        egui::Key::Num9 => "9",
        egui::Key::Delete => "Delete",
        egui::Key::Home => "Home",
        egui::Key::Space => "Space",
        egui::Key::Enter => "Enter",
        egui::Key::Tab => "Tab",
        egui::Key::Escape => "Escape",
        egui::Key::Backspace => "Backspace",
        egui::Key::ArrowUp => "Up",
        egui::Key::ArrowDown => "Down",
        egui::Key::ArrowLeft => "Left",
        egui::Key::ArrowRight => "Right",
        _ => return None,
    })
}

pub fn parse_combo(combo: &str) -> Option<ParsedCombo> {
    let mut ctrl = false;
    let mut shift = false;
    let mut alt = false;
    let mut key = None;
    for part in combo.split('+') {
        let p = part.trim();
        if p.is_empty() { continue; }
        match p.to_uppercase().as_str() {
            "CTRL" | "CONTROL" | "CMD" | "COMMAND" => ctrl = true,
            "SHIFT" => shift = true,
            "ALT" | "OPTION" => alt = true,
            other => key = key_from_str(other),
        }
    }
    key.map(|k| ParsedCombo { ctrl, shift, alt, key: k })
}

pub fn is_combo_pressed(ctx: &egui::Context, p: &ParsedCombo) -> bool {
    let mods = ctx.input(|i| i.modifiers);
    if mods.command != p.ctrl || mods.shift != p.shift || mods.alt != p.alt {
        return false;
    }
    ctx.input(|i| i.key_pressed(p.key))
}

// Перехватывает следующее нажатие клавиш и возвращает строку вида "Ctrl+Shift+Z"
pub fn capture_combo(ctx: &egui::Context) -> Option<String> {
    let events = ctx.input(|i| i.events.clone());
    for ev in events {
        if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = ev {
            if let Some(name) = key_to_name(key) {
                let mut parts: Vec<String> = Vec::new();
                if modifiers.command { parts.push("Ctrl".into()); }
                if modifiers.shift { parts.push("Shift".into()); }
                if modifiers.alt { parts.push("Alt".into()); }
                parts.push(name.to_string());
                return Some(parts.join("+"));
            }
        }
    }
    None
}
