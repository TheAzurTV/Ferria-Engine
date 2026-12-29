# ferria-editor
Редактор: UI, Scene Graph, 2D/3D viewport (wgpu), файлы, просмотр кода, настройки.
pub: EditorState, EditorAction, WorkspaceTab,
     scene::{Scene, Entity, EntityKind, Transform},
     viewport::{ViewportState, Camera3D, GizmoMode, render_viewport},
     files::FilesState, code::CodeState,
     settings_ui::{SettingsWindowState, ProjectSettingsWindowState},
     hotkeys::{ACTIONS, parse_combo, is_combo_pressed, capture_combo},
     gpu::{RenderData, FerriaCallback}
