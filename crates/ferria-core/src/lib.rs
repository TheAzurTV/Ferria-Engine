//! Ferria Engine — ядро: настройки движка, горячие клавиши, конфигурация.

use serde::{Deserialize, Deserializer, Serialize};
use std::fs;
use std::path::PathBuf;

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode { TwoD, ThreeD }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScriptLanguage { Rust, Lua, Cpp }

// Встроенный редактор удалён. Остались только внешние.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CodeEditorBackend {
    VsCode,
    Neovim,
    Helix,
}

impl Default for CodeEditorBackend {
    fn default() -> Self { CodeEditorBackend::VsCode }
}

// Терпим старые конфиги с "BuiltIn" — мягко мапим в VsCode.
fn de_code_editor<'de, D: Deserializer<'de>>(d: D) -> Result<CodeEditorBackend, D::Error> {
    let s = String::deserialize(d)?;
    Ok(match s.as_str() {
        "VsCode" => CodeEditorBackend::VsCode,
        "Neovim" => CodeEditorBackend::Neovim,
        "Helix" => CodeEditorBackend::Helix,
        _ => CodeEditorBackend::VsCode,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RendererBackend { OpenGl, Vulkan }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeyBinding {
    pub action: String,
    pub combo: String,
}

fn b(action: &str, combo: &str) -> KeyBinding {
    KeyBinding { action: action.into(), combo: combo.into() }
}

pub fn default_bindings() -> Vec<KeyBinding> {
    vec![
        b("gizmo.move", "W"),
        b("gizmo.rotate", "E"),
        b("gizmo.scale", "R"),
        b("view.grid", "G"),
        b("view.axes", "O"),
        b("view.camera_reset", "H"),
        b("edit.undo", "Ctrl+Z"),
        b("edit.redo", "Ctrl+Shift+Z"),
        b("edit.redo", "Ctrl+Y"),
        b("edit.copy", "Ctrl+C"),
        b("edit.paste", "Ctrl+V"),
        b("edit.duplicate", "Ctrl+D"),
        b("edit.delete", "Delete"),
        b("file.save", "Ctrl+S"),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeySettings {
    #[serde(default = "default_bindings")]
    pub bindings: Vec<KeyBinding>,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        Self { bindings: default_bindings() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineSettings {
    #[serde(default = "d_ui")] pub ui_scale: f32,
    #[serde(default = "d_true")] pub dark_mode: bool,
    #[serde(default = "d_lang")] pub script_language: ScriptLanguage,
    #[serde(default, deserialize_with = "de_code_editor")] pub code_editor: CodeEditorBackend,
    #[serde(default = "d_fov")] pub camera_fov: f32,
    #[serde(default = "d_renderer")] pub renderer: RendererBackend,
    #[serde(default = "d_true")] pub show_grid: bool,
    #[serde(default = "d_true")] pub show_axes: bool,
    #[serde(default = "d_sens")] pub camera_sensitivity: f32,
    #[serde(default = "d_grid")] pub grid_extent: u32,
    #[serde(default)] pub hotkeys: HotkeySettings,
}

fn d_ui() -> f32 { 1.0 }
fn d_true() -> bool { true }
fn d_lang() -> ScriptLanguage { ScriptLanguage::Lua }
fn d_fov() -> f32 { 50.0 }
fn d_renderer() -> RendererBackend { RendererBackend::OpenGl }
fn d_sens() -> f32 { 1.0 }
fn d_grid() -> u32 { 10 }

impl Default for EngineSettings {
    fn default() -> Self {
        Self {
            ui_scale: d_ui(), dark_mode: d_true(), script_language: d_lang(),
            code_editor: CodeEditorBackend::default(), camera_fov: d_fov(), renderer: d_renderer(),
            show_grid: d_true(), show_axes: d_true(),
            camera_sensitivity: d_sens(), grid_extent: d_grid(),
            hotkeys: HotkeySettings::default(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ferria")
}

pub fn settings_path() -> PathBuf { config_dir().join("settings.json") }

pub fn load_settings() -> EngineSettings {
    let path = settings_path();
    let Ok(text) = fs::read_to_string(&path) else { return EngineSettings::default(); };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        log::warn!("Не удалось разобрать {:?}: {}", path, e);
        EngineSettings::default()
    })
}

pub fn save_settings(settings: &EngineSettings) {
    let path = settings_path();
    if let Some(parent) = path.parent() { let _ = fs::create_dir_all(parent); }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        if let Err(e) = fs::write(&path, json) {
            log::warn!("Не удалось записать {:?}: {}", path, e);
        }
    }
}
