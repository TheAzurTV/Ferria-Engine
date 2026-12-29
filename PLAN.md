# План рефакторинга ferria-editor

Цель: файл ≤ 300 строк, один файл — одна тема.
Порядок — от простого к сложному.
После каждого шага: nix-shell --run "cargo check -p ferria-runtime"

## Шаг 1. settings_ui.rs -> settings/
- settings/mod.rs       — pub use engine, project
- settings/engine.rs    — вкладки настроек движка
- settings/project.rs   — окно настроек проекта

## Шаг 2. files.rs -> files/
- files/mod.rs
- files/state.rs        — FilesState, FileOp, undo
- files/ops.rs          — create_new, collect_snapshot, restore, delete_paths
- files/ui.rs           — render_files_tab, paint_row

## Шаг 3. code.rs -> code/
- code/mod.rs
- code/state.rs         — CodeState
- code/runner.rs        — run_lua, launch_external
- code/ui.rs            — render_code_tab

## Шаг 4. scene.rs -> scene/
- scene/mod.rs
- scene/entity.rs       — Entity, EntityKind
- scene/transform.rs    — Transform, local_matrix
- scene/hierarchy.rs    — parent/children, world_matrix, reparent, visibility
- scene/io.rs           — save_to_file / load_from_file
- scene/snapshot.rs     — to_snapshot/from_snapshot, paste, subtree

## Шаг 5. viewport.rs -> viewport/
- viewport/mod.rs       — render_viewport + ViewportState
- viewport/camera.rs    — Camera3D
- viewport/input.rs     — мышь/клавиши/зум/панорама
- viewport/picking.rs   — pick_3d / hit_test / hit_gizmo
- viewport/gizmo.rs     — apply_gizmo_3d/2d, draw_gizmo_3d/2d
- viewport/render3d.rs  — сбор 3D-геометрии
- viewport/render2d.rs  — сбор 2D-геометрии
- viewport/axis.rs      — draw_axis_corner

## Шаг 6. lib.rs -> editor/
- editor/mod.rs         — EditorState, show()
- editor/topbar.rs      — верхняя панель + меню Ferria Engine
- editor/hierarchy.rs   — дерево иерархии + DnD + иконки
- editor/inspector.rs   — панель инспектора
- editor/history.rs     — SceneHistory + undo/redo
- editor/hotkeys.rs     — обработка действий хоткеев
