//! Ferria Engine — ядро: настройки движка, режимы, конфигурация.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode { TwoD, ThreeD }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScriptLanguage { Rust, Lua, Cpp }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeEditorBackend { BuiltIn, VsCode, Neovim, Helix }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RendererBackend { OpenGl, Vulkan }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineSettings {
    #[serde(default = "d_ui")] pub ui_scale: f32,
    #[serde(default = "d_true")] pub dark_mode: bool,
    #[serde(default = "d_lang")] pub script_language: ScriptLanguage,
    #[serde(default = "d_editor")] pub code_editor: CodeEditorBackend,
    #[serde(default = "d_fov")] pub camera_fov: f32,
    #[serde(default = "d_renderer")] pub renderer: RendererBackend,
    #[serde(default = "d_true")] pub show_grid: bool,
    #[serde(default = "d_true")] pub show_axes: bool,
    #[serde(default = "d_sens")] pub camera_sensitivity: f32,
    #[serde(default = "d_grid")] pub grid_extent: u32,
}
fn d_ui() -> f32 { 1.0 }
fn d_true() -> bool { true }
fn d_lang() -> ScriptLanguage { ScriptLanguage::Lua }
fn d_editor() -> CodeEditorBackend { CodeEditorBackend::BuiltIn }
fn d_fov() -> f32 { 50.0 }
fn d_renderer() -> RendererBackend { RendererBackend::OpenGl }
fn d_sens() -> f32 { 1.0 }
fn d_grid() -> u32 { 10 }

impl Default for EngineSettings {
    fn default() -> Self {
        Self {
            ui_scale: d_ui(), dark_mode: d_true(), script_language: d_lang(),
            code_editor: d_editor(), camera_fov: d_fov(), renderer: d_renderer(),
            show_grid: d_true(), show_axes: d_true(),
            camera_sensitivity: d_sens(), grid_extent: d_grid(),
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
        if let Err(e) = fs::write(&path, json) { log::warn!("Не удалось записать {:?}: {}", path, e); }
    }
}
