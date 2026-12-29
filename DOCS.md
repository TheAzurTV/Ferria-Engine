# Ferria Engine — Alpha 0.2

## 1. Что это
Ferria Engine — движок/редактор на Rust: Scene Graph, 2D/3D вьюпорт на GPU (wgpu),
менеджер проектов, LuaJIT-скрипты, проводник файлов, просмотр и внешний редактор кода.
Alpha 0.2 — рабочий фундамент, не игровой конструктор.

## 2. Запуск (NixOS)
Из корня проекта:
    nix-shell --run "cargo run -p ferria-runtime"
Проверка компиляции:
    nix-shell --run "cargo check -p ferria-runtime"
Чистый лог (без zbus/egui-winit/EGL спама):
    RUST_LOG=warn nix-shell --run "cargo run -p ferria-runtime"
Только OpenGL:
    WGPU_BACKEND=gl nix-shell --run "cargo run -p ferria-runtime"
Только Vulkan:
    WGPU_BACKEND=vulkan nix-shell --run "cargo run -p ferria-runtime"

## 3. Структура workspace (7 крейтов)
ferria-engine/
├── Cargo.toml
├── shell.nix
├── DOCS.md            — этот файл
├── README.md          — краткая шапка
├── AGENTS.md          — инструкция для ИИ-ассистентов
├── PLAN.md            — план рефакторинга редактора на модули
└── crates/
    ├── ferria-core/       — настройки, HotKeys, пути к конфигу
    ├── ferria-project/    — проекты, манифест, недавние
    ├── ferria-scripting/  — LuaJIT через mlua
    ├── ferria-editor/     — редактор: UI, сцена, вьюпорт, GPU, файлы, код
    ├── ferria-runtime/    — точка входа: лаунчер + переключение экранов
    ├── ferria-platform/   — задел на окно/ввод (пока пусто)
    └── ferria-render/     — задел на отдельный рендер (пока пусто)

## 4. Карта модулей

### ferria-core/src/lib.rs
- ViewMode(TwoD|ThreeD), ScriptLanguage(Rust|Lua|Cpp)
- CodeEditorBackend(VsCode|Neovim|Helix) — встроенного редактора нет
- RendererBackend(OpenGl|Vulkan)
- EngineSettings: ui_scale, dark_mode, script_language, code_editor,
  renderer, camera_fov, camera_sensitivity, show_grid, show_axes,
  grid_extent, hotkeys: HotkeySettings
- HotkeySettings { bindings: Vec<KeyBinding> }, KeyBinding { action, combo }
- default_bindings(): gizmo.move/rotate/scale, view.grid/axes/camera_reset,
  edit.undo/redo/copy/paste/duplicate/delete, file.save
- config_dir(), settings_path() -> ~/.config/ferria/settings.json
- load_settings(), save_settings()
- Deserializer для code_editor терпит старое значение "BuiltIn" -> VsCode

### ferria-project/src/lib.rs
- ProjectManifest / ProjectEntry: name, engine_version, dimension,
  default_language, renderer (+ path в Entry)
- recent_file() -> ~/.config/ferria/recent_projects.json
- load_recent / save_recent / add_to_recent / remove_from_recent
- create_project(parent, name, dimension, language, renderer)
- open_project(path) -> ProjectEntry
- save_project(entry) — перезаписывает ferria.project.json

### ferria-scripting/src/lib.rs
- LuaRuntime::new(): перехватывает print, добавляет ferria.log
- LuaRuntime::run(code) -> Result<Vec<String>, String>

### ferria-editor/src/scene.rs
- EntityKind: Cube3D | Sprite2D | Camera | Light
- Transform: position[3], rotation_deg[3], scale[3]; local_matrix()
- Entity: id, name, kind, visible, locked, color[r,g,b], transform, parent
- Scene: entities, selected_id, collapsed, dimension, next_id
- Scene::new(dimension) — стартовая 2D или 3D сцена
- add(kind, world_pos, parent), children_of, has_children
- parent_world_matrix, world_matrix, world_position, world_delta_to_local
- is_effectively_visible, hidden_by_parent, is_descendant_of
- set_parent_keep_world(child, new_parent)
- delete_entity(id) — вместе с потомками
- save_to_file(path) / load_from_file(path) — scenes/main.scene.json
- to_snapshot / from_snapshot — снимки для undo/redo
- subtree_entities(root) / paste_entities(slice, offset) — copy/paste

### ferria-editor/src/gpu.rs
- Vertex3D / VertexLine / Vertex2D / Uniforms
- RenderData: uniforms, vertices_3d, vertices_lines, vertices_overlay, vertices_2d
- GpuResources: пайплайны 3D / линий / 2D, uniform + vertex буферы
- FerriaCallback (impl egui_wgpu::CallbackTrait)
- Шейдеры: SHADER_3D (освещение + unlit), SHADER_LINES, SHADER_2D

### ferria-editor/src/viewport.rs
- PX_PER_UNIT_2D = 80.0
- GizmoMode(Translate|Rotate|Scale), GizmoPart(AxisX/Y/Z, RingX/Y/Z, ScaleX/Y/Z)
- Camera3D: yaw, pitch, distance, target, fov_y_deg + eye/view_proj/basis
- ViewportState: cam, pan_2d, zoom_2d, drag_2d/3d_entity, wireframe, unlit,
  gizmo_mode, active_gizmo, hover_gizmo, last_pointer_pos
- project(), world_to_screen_2d(), ortho_2d()
- local_axes_3d / local_axes_2d
- pick_3d(), hit_gizmo_3d / hit_gizmo_2d
- apply_gizmo_3d / apply_gizmo_2d
- draw_gizmo_3d / draw_gizmo_2d
- render_viewport(...) — главная функция кадра
- draw_axis_corner() — оси XYZ в правом верхнем углу

### ferria-editor/src/files.rs
- FilesState: current_dir, selected (HashSet), confirm_delete, search, rename,
  back_stack, forward_stack, undo_stack
- FileOp: Create | Delete(snapshot) | Rename
- FilesState::undo() — файловая отмена
- render_files_tab() — верхняя панель (<, >, ^, Проект, + Создать), поиск,
  список, inline-переименование, ПКМ-меню, Ctrl+клик мультивыделение
- create_new(), collect_snapshot(), restore_snapshot(), delete_paths()

### ferria-editor/src/code.rs
- CodeState: open_file, buffer (read-only), console_logs, lua, console_height
- load_file(), run_lua(), launch_external(backend)
- lang_of / lang_label / lang_color
- render_code_tab() — просмотр файла, «Перечитать», «▶ Запустить (LuaJIT)»,
  «Открыть в <редакторе>»; консоль внизу сохраняет высоту

### ferria-editor/src/settings_ui.rs
- SettingsTab(Interface|Viewport|Render|Scripting|Hotkeys|System)
- SettingsWindowState + show_settings_window()
  — вкладки, секции, «Сохранить», «Сбросить все настройки»
  — HotKeys: список действий + «+» (захват клавиш), «x» (удалить),
    «Сбросить горячие клавиши»
- ProjectSettingsWindowState + show_project_settings_window()
  — имя, язык по умолчанию, рендерер, размерность (readonly), путь, версия

### ferria-editor/src/hotkeys.rs
- ACTIONS: список (action_id, title)
- parse_combo, is_combo_pressed, capture_combo, key_from_str, key_to_name
- action_title(id)

### ferria-editor/src/lib.rs
- EditorAction(None|BackToLauncher)
- WorkspaceTab(Files|Scene|Code)
- TreeDndState — состояние drag & drop в иерархии
- SceneHistory — undo/redo стеки снимков сцены
- EditorState: project, settings, applied_ui_scale, scene, viewport, code, files,
  settings_ui, project_settings_ui, active_tab, status, gpu_data, target_format,
  tree_dnd, history, clipboard
- EditorState::new(project, target_format)
- show(ctx) -> EditorAction — обёртка: hotkeys -> show_ui -> история
- show_ui(ctx) — топбар, вкладки, иерархия, инспектор, вьюпорт
- handle_hotkeys(ctx), update_scene_history(ctx)
- save_project_files()
- SelInfo, TreeAction, apply_tree_action, draw_tree, apply_tree_dnd
- Иконки: icon_arrow, icon_eye, icon_lock (рисуются кодом, не шрифтом)

### ferria-runtime/src/main.rs
- Screen(Launcher|Editor)
- FerriaApp: экран, недавние, диалог создания, настройки, target_format
- enter_editor(entry) — открывает проект, запоминает renderer
- update(ctx) — экран лаунчера или редактора
- main() — eframe::NativeOptions с renderer: Wgpu и viewport размером 1600x900

### ferria-platform и ferria-render
Пока пустые lib.rs. Задел на будущее.

## 5. Форматы файлов проекта
ferria.project.json:
  { "name", "engine_version", "dimension": "2d"|"3d",
    "default_language": "rust"|"lua"|"cpp", "renderer": "opengl"|"vulkan" }

scenes/main.scene.json:
  { "version", "dimension", "next_id", "selected_id", "entities": [
      { "id", "name", "kind", "visible", "locked", "color": [r,g,b],
        "transform": { "position", "rotation_deg", "scale" },
        "parent": null|id }
  ] }

scripts/main.lua — стартовый скрипт проекта.

## 6. Как пользоваться
1. Запустить.
2. «+ Создать проект»: имя, 2D/3D, язык, рендерер, папка → «Готово».
3. «Открыть проект» или клик по недавнему.
4. Вкладка «Сцена»:
   - слева иерархия: иконки (стрелка, глаз, замок), DnD (перетаскивание),
     ПКМ — добавить дочерний / сделать дочерним / отвязать / удалить;
   - справа инспектор: имя, тип, видимость, замок, цвет, родитель,
     локальный трансформ, мировой трансформ (вычислено);
   - в центре вьюпорт.
   Камера 3D: ПКМ — орбита, Shift+ПКМ/СКМ — панорама, колесо — зум.
   2D: СКМ/ПКМ — панорама, колесо — зум.
   ЛКМ: выбрать объект / тащить за гизмо.
   Гизмо: Move (W), Rotate (E), Scale (R). Оси локальные.
   Кнопки вида: Сплошной / Каркас / Без света / Сетка / Оси.
5. Вкладка «Файлы»: <, >, ^, Проект; + Создать (Папка/Lua/Rust/C/C++/Текст);
   клик по папке — войти, клик по файлу — выделить, двойной — открыть в коде;
   Ctrl+клик — мультивыделение; ПКМ по пустому месту — меню создания;
   Ctrl+Z — отмена файловой операции.
6. Вкладка «Код»: открытый файл (read-only), «Перечитать», «▶ Запустить (LuaJIT)»,
   «Открыть в <внешнем редакторе>»; консоль внизу (тянется мышью, помнит высоту).
7. Меню «Ferria Engine»: Сохранить проект, Выход из проекта,
   Настройки движка, Настройки проекта.

## 7. Горячие клавиши (по умолчанию)
- W / E / R — режимы гизмо (Move / Rotate / Scale)
- G — сетка, O — оси, H — сброс камеры
- Ctrl+Z — отмена (сцена или файлы в зависимости от вкладки)
- Ctrl+Shift+Z / Ctrl+Y — повтор
- Ctrl+C / Ctrl+V / Ctrl+D — копировать / вставить / дублировать (с потомками)
- Delete — удалить выбранное (если не заблокировано)
- Ctrl+S — сохранить проект
Все переназначаются в Настройки движка -> Горячие клавиши.

## 8. Ограничения Alpha 0.2
- Нет текстур, мешей, звука — только однотонные примитивы.
- Нет кнопки Play/Stop и игрового цикла.
- LuaJIT пока только печатает в консоль; сцену не меняет.
- 3D без depth-буфера: грани сортируются по глубине, возможны артефакты.
- Встроенного редактора кода нет: только просмотр + внешний редактор.
- OpenGL/Vulkan на старте задаётся WGPU_BACKEND; UI-переключатель
  сохраняется в настройках, применяется при следующем запуске.
- 2D-спрайты — однотонные прямоугольники, не текстуры.

## 9. Куда смотреть, если хочешь изменить
- Цвет/размер/имя/видимость/замок объектов — scene.rs + inspector в lib.rs.
- Новый тип сущности — EntityKind в scene.rs, ветки в viewport.rs,
  кнопки в lib.rs, геометрия в gpu.rs.
- Шейдеры/освещение — gpu.rs.
- UI редактора — lib.rs, settings_ui.rs, files.rs, code.rs.
- Горячие клавиши — hotkeys.rs + обработка в lib.rs::handle_hotkeys.
- Настройки движка — ferria-core/src/lib.rs.
- Проекты/манифест/недавние — ferria-project/src/lib.rs.
- Lua — ferria-scripting/src/lib.rs + code.rs.
- Лаунчер/точка входа — ferria-runtime/src/main.rs.
- Окружение NixOS — shell.nix.

## 10. Шпаргалка команд
Запуск:            nix-shell --run "cargo run -p ferria-runtime"
Проверка:          nix-shell --run "cargo check -p ferria-runtime"
Чистый лог:        RUST_LOG=warn nix-shell --run "cargo run -p ferria-runtime"
Только OpenGL:     WGPU_BACKEND=gl nix-shell --run "cargo run -p ferria-runtime"
Только Vulkan:     WGPU_BACKEND=vulkan nix-shell --run "cargo run -p ferria-runtime"
Размеры файлов:    find crates -name '*.rs' | xargs wc -l | sort -n
Список pub API:    grep -rnE "^pub (fn|struct|enum|trait|const|type)" crates/ --include='*.rs'
