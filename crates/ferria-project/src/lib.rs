//! Управление проектами и списком недавних.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MANIFEST_FILE: &str = "ferria.project.json";
const MAX_RECENT: usize = 10;

fn d_dim() -> String { "3d".into() }
fn d_lang() -> String { "lua".into() }
fn d_renderer() -> String { "opengl".into() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectManifest {
    pub name: String,
    pub engine_version: String,
    #[serde(default = "d_dim")] pub dimension: String,
    #[serde(default = "d_lang")] pub default_language: String,
    #[serde(default = "d_renderer")] pub renderer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectEntry {
    pub name: String,
    pub path: PathBuf,
    pub engine_version: String,
    #[serde(default = "d_dim")] pub dimension: String,
    #[serde(default = "d_lang")] pub default_language: String,
    #[serde(default = "d_renderer")] pub renderer: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RecentList { projects: Vec<ProjectEntry> }

fn recent_file() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ferria").join("recent_projects.json")
}

pub fn load_recent() -> Vec<ProjectEntry> {
    let file = recent_file();
    let Ok(text) = fs::read_to_string(&file) else { return Vec::new(); };
    serde_json::from_str::<RecentList>(&text).map(|l| l.projects).unwrap_or_default()
}

pub fn save_recent(projects: &[ProjectEntry]) {
    let file = recent_file();
    if let Some(p) = file.parent() { let _ = fs::create_dir_all(p); }
    if let Ok(json) = serde_json::to_string_pretty(&RecentList { projects: projects.to_vec() }) {
        let _ = fs::write(&file, json);
    }
}

pub fn add_to_recent(entry: ProjectEntry) -> Vec<ProjectEntry> {
    let mut list = load_recent();
    list.retain(|p| p.path != entry.path);
    list.insert(0, entry);
    list.truncate(MAX_RECENT);
    save_recent(&list);
    list
}

pub fn remove_from_recent(path: &Path) -> Vec<ProjectEntry> {
    let mut list = load_recent();
    list.retain(|p| p.path != path);
    save_recent(&list);
    list
}

// Создаёт проект; renderer: "opengl" | "vulkan"
pub fn create_project(
    parent_dir: &Path,
    name: &str,
    dimension: &str,
    language: &str,
    renderer: &str,
) -> Result<ProjectEntry, String> {
    let name = name.trim();
    if name.is_empty() { return Err("Имя проекта пустое".into()); }
    let project_dir = parent_dir.join(name);
    fs::create_dir_all(&project_dir).map_err(|e| format!("папка проекта: {e}"))?;
    for sub in ["assets", "scenes", "scripts"] {
        fs::create_dir_all(project_dir.join(sub)).map_err(|e| format!("{sub}: {e}"))?;
    }
    let manifest = ProjectManifest {
        name: name.to_string(),
        engine_version: ENGINE_VERSION.to_string(),
        dimension: dimension.to_string(),
        default_language: language.to_string(),
        renderer: renderer.to_string(),
    };
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| format!("манифест: {e}"))?;
    fs::write(project_dir.join(MANIFEST_FILE), json).map_err(|e| format!("запись: {e}"))?;

    let (fname, template) = match language {
        "rust" => ("main.rs", "fn main() {\n    println!(\"Hello Ferria (Rust)!\");\n}\n"),
        "cpp" => ("main.cpp", "#include <cstdio>\nint main() { printf(\"Hello Ferria (C/C++)!\\n\"); return 0; }\n"),
        _ => ("main.lua", "print(\"Hello Ferria (LuaJIT)!\")\n"),
    };
    fs::write(project_dir.join("scripts").join(fname), template).map_err(|e| format!("{fname}: {e}"))?;

    let entry = ProjectEntry {
        name: manifest.name,
        path: project_dir,
        engine_version: manifest.engine_version,
        dimension: manifest.dimension,
        default_language: manifest.default_language,
        renderer: manifest.renderer,
    };
    add_to_recent(entry.clone());
    Ok(entry)
}

pub fn open_project(path: &Path) -> Result<ProjectEntry, String> {
    let text = fs::read_to_string(path.join(MANIFEST_FILE))
        .map_err(|e| format!("манифест не найден: {e}"))?;
    let m: ProjectManifest = serde_json::from_str(&text).map_err(|e| format!("разбор: {e}"))?;
    let entry = ProjectEntry {
        name: m.name,
        path: path.to_path_buf(),
        engine_version: m.engine_version,
        dimension: m.dimension,
        default_language: m.default_language,
        renderer: m.renderer,
    };
    add_to_recent(entry.clone());
    Ok(entry)
}

pub fn save_project(entry: &ProjectEntry) -> Result<(), String> {
    let m = ProjectManifest {
        name: entry.name.clone(),
        engine_version: entry.engine_version.clone(),
        dimension: entry.dimension.clone(),
        default_language: entry.default_language.clone(),
        renderer: entry.renderer.clone(),
    };
    let json = serde_json::to_string_pretty(&m).map_err(|e| format!("сериализация: {e}"))?;
    fs::write(entry.path.join(MANIFEST_FILE), json).map_err(|e| format!("запись: {e}"))
}
