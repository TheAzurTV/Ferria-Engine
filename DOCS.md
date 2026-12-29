# Ferria Engine — Alpha 0.1

## 1. Что это
Ferria Engine — движок/редактор на Rust: Scene Graph, 2D/3D вьюпорт на GPU (wgpu),
менеджер проектов, LuaJIT-скрипты, встроенный редактор кода и файлов.
Alpha 0.1 — это рабочий фундамент, а не готовый инструмент для игр.

## 2. Запуск (NixOS)
Из корня проекта:
    nix-shell --run "cargo run -p ferria-runtime"

Почему nix-shell: он задаёт LD_LIBRARY_PATH для Wayland/OpenGL/Vulkan.
Если Vulkan на гибридной графике (NVIDIA + AMD) капризничает:
    WGPU_BACKEND=gl nix-shell --run "cargo run -p ferria-runtime"
или:
    WGPU_BACKEND=vulkan nix-shell --run "cargo run -p ferria-runtime"

Выбор OpenGL/Vulkan в UI сохраняется в настройках/манифесте,
но фактический бэкенд на старте сейчас задаётся переменной WGPU_BACKEND.

## 3. Структура workspace (7 крейтов)
ferria-engine/
├── Cargo.toml          # workspace, общие зависимости
├── shell.nix           # окружение NixOS
├── DOCS.md             # этот файл
├── README.md           # краткая шапка
└── crates/
    ├── ferria-core/       # настройки движка, пути, сериализация
    ├── ferria-project/    # проекты, манифест, недавние
    ├── ferria-scripting/  # LuaJIT через mlua
    ├── ferria-editor/     # редактор: UI, сцена, вьюпорт, GPU
    ├── ferria-runtime/    # точка входа: лаунчер + переключение экранов
    ├── ferria-platform/   # задел на будущее (пока пусто)
    └── ferria-render/     # задел на будущее (пока пусто)

Важно: фактический рендер сейчас лежит в ferria-editor/src/gpu.rs.
Крейты ferria-platform и ferria-render — пустые заглушки, чтобы потом
вынести туда окно/ввод и рендер без переписывания всего.

## 4. Карта файлов

### Корень
- Cargo.toml — workspace, список крейтов и версии общих зависимостей.
- shell.nix — NixOS-окружение: cargo, rustc, wayland, libGL, vulkan-loader и т.д.
- DOCS.md / README.md — документация.

### crates/ferria-core/src/lib.rs
Ядро настроек. Здесь нет UI и рендера.
- ViewMode (TwoD / ThreeD)
- ScriptLanguage (Rust / Lua / Cpp)
- CodeEditorBackend (BuiltIn / VsCode / Neovim / Helix)
- RendererBackend (OpenGl / Vulkan)
- EngineSettings: ui_scale, dark_mode, script_language, code_editor,
  camera_fov, renderer, show_grid, show_axes, camera_sensitivity, grid_extent
- config_dir() -> ~/.config/ferria
- settings_path() -> ~/.config/ferria/settings.json
- load_settings() / save_settings()

### crates/ferria-project/src/lib.rs
Проекты и список недавних.
- ProjectManifest: name, engine_version, dimension, default_language, renderer
- ProjectEntry: то же + path
- recent_file() -> ~/.config/ferria/recent_projects.json
- load_recent() / save_recent() / add_to_recent() / remove_from_recent()
- create_project(parent, name, dimension, language, renderer)
  создаёт папки assets/scenes/scripts, манифест и стартовый скрипт
- open_project(path) — читает ferria.project.json
- save_project(entry) — перезаписывает манифест

### crates/ferria-scripting/src/lib.rs
LuaJIT через mlua.
- LuaRuntime::new() — создаёт Lua, перехватывает print() и ferria.log()
- LuaRuntime::run(code) -> Result<Vec<String>, String>
  выполняет код, возвращает строки лога

### crates/ferria-editor/src/scene.rs
Scene Graph: данные сцены без UI.
- EntityKind: Cube3D, Sprite2D, Camera, Light
- Transform: position [x,y,z], rotation_deg [x,y,z], scale [x,y,z]
- Entity: id, name, kind, visible, color [r,g,b], transform, parent
- Scene: entities, selected_id, collapsed, next_id
- Scene::new(dimension) — стартовая сцена (2D или 3D)
- add(kind, world_pos, parent) — добавить сущность
- world_matrix(id), world_position(id), world_delta_to_local(id, delta)
- is_effectively_visible(id), hidden_by_parent(id)
- set_parent_keep_world(child, new_parent) — репарент без телепортации
- delete_entity(id) — удаляет объект и всех потомков
- save_to_file(path, dimension) / load_from_file(path) — scenes/main.scene.json

### crates/ferria-editor/src/gpu.rs
GPU-рендер через wgpu.
- Vertex3D, VertexLine, Vertex2D, Uniforms
- RenderData: uniforms + vertices_3d + vertices_lines + vertices_overlay + vertices_2d
- GpuResources: пайплайны, uniform-буфер, vertex-буферы
- FerriaCallback — реализует egui_wgpu::CallbackTrait (prepare / paint)
- Шейдеры: SHADER_3D (освещение), SHADER_LINES (сетка/оси/гизмо), SHADER_2D (спрайты)

### crates/ferria-editor/src/viewport.rs
Вьюпорт: камера, ввод, гизмо, сбор геометрии.
- PX_PER_UNIT_2D = 80.0
- GizmoMode: Translate / Rotate / Scale
- GizmoPart: AxisX/Y/Z, RingX/Y/Z, ScaleX/Y/Z
- Camera3D: yaw, pitch, distance, target, fov_y_deg + eye/view_proj/basis
- ViewportState: cam, pan_2d, zoom_2d, drag_*, wireframe, unlit,
  gizmo_mode, active_gizmo, hover_gizmo, last_pointer_pos
- project(), world_to_screen_2d(), ortho_2d()
- local_axes_3d()/local_axes_2d() — локальные оси объекта для гизмо
- pick_3d() — выбор объекта в 3D по bbox
- hit_gizmo_3d()/hit_gizmo_2d() — попадание по стрелкам/кольцам
- apply_gizmo_3d()/apply_gizmo_2d() — перемещение/вращение/масштаб
- draw_gizmo_3d()/draw_gizmo_2d()
- render_viewport() — главная функция кадра
- draw_axis_corner() — оси XYZ в правом верхнем углу

### crates/ferria-editor/src/code.rs
Вкладка «Код».
- CodeState: open_file, buffer, saved_buffer, console_logs, lua, language_filter
- load_file(), save(), run_lua(), launch_external()
- collect_files(), lang_of(), lang_label(), lang_color()
- render_code_tab()

### crates/ferria-editor/src/files.rs
Вкладка «Файлы».
- FilesState: current_dir, selected, confirm_delete, search, rename
- FileAction: OpenInCode / EnterDir / Delete / StartRename
- render_files_tab() — таблица, поиск, создание, переименование, удаление

### crates/ferria-editor/src/settings_ui.rs
Окна настроек.
- SettingsWindowState + show_settings_window() — настройки движка
- ProjectSettingsWindowState + show_project_settings_window() — настройки проекта

### crates/ferria-editor/src/lib.rs
Главный UI редактора.
- EditorAction: None / BackToLauncher
- WorkspaceTab: Files / Scene / Code
- EditorState: project, settings, applied_ui_scale, scene, viewport,
  code, files, settings_ui, project_settings_ui, active_tab, status,
  gpu_data, target_format
- EditorState::new(project, target_format) — загружает сцену, если есть
- show(ctx) — верхняя панель, вкладки, иерархия, инспектор, вьюпорт
- save_project_files() — scenes/main.scene.json + манифест
- SelInfo, TreeAction, apply_tree_action(), draw_tree()

### crates/ferria-runtime/src/main.rs
Точка входа.
- Screen: Launcher / Editor
- FerriaApp: экран, недавние, диалог создания, настройки, target_format
- enter_editor(entry) — открывает проект и запоминает renderer
- update(ctx) — лаунчер (создать/открыть/настройки/недавние) или редактор
- main() — eframe::NativeOptions с renderer: Wgpu

### crates/ferria-platform и ferria-render
Пока пустые lib.rs. Задел на будущее.

## 5. Форматы файлов проекта
ferria.project.json:
  { "name", "engine_version", "dimension": "2d"|"3d",
    "default_language": "rust"|"lua"|"cpp", "renderer": "opengl"|"vulkan" }

scenes/main.scene.json:
  { "version", "dimension", "next_id", "selected_id", "entities": [
      { "id", "name", "kind", "visible", "color": [r,g,b],
        "transform": { "position", "rotation_deg", "scale" },
        "parent": null|id }
  ] }

scripts/main.lua — стартовый скрипт проекта.

## 6. Как пользоваться
1. Запустить.
2. «+ Создать проект»: имя, 2D/3D, язык, рендерер, папка → «Готово».
3. «Открыть проект» или клик по недавнему.
4. Вкладка «Сцена»:
   - слева иерархия (ПКМ: добавить дочерний, удалить, отвязать),
   - справа инспектор (локальный и мировой трансформ, родитель, цвет),
   - в центре вьюпорт.
   Камера 3D: ПКМ — орбита, Shift+ПКМ/СКМ — панорама, колесо — зум.
   2D: СКМ/ПКМ — панорама, колесо — зум.
   ЛКМ: выбрать объект / тащить за гизмо.
   Гизмо: Move (W), Rotate (E), Scale (R). Оси локальные.
   Кнопки вида: Сплошной / Каркас / Без света / Сетка / Оси.
5. Вкладка «Файлы»: поиск, создание папок и файлов, переименование, удаление.
6. Вкладка «Код»: выбрать скрипт, «Сохранить», «Запустить (LuaJIT)»,
   консоль внизу (тянется мышью).
7. Меню «Ferria Engine»: Сохранить проект, Выход из проекта,
   Настройки движка, Настройки проекта.

## 7. Ограничения Alpha 0.1
- Нет текстур, мешей, звука — только однотонные примитивы.
- Нет кнопки Play/Stop и игрового цикла.
- LuaJIT пока только печатает в консоль, не меняет сцену.
- Нет undo/redo.
- 3D без depth-буфера (грани сортируются по глубине), возможны артефакты.
- Выбор OpenGL/Vulkan в UI не переключает бэкенд на лету;
  на старте используется WGPU_BACKEND (или выбор wgpu по умолчанию).
- Нет выделения рамкой, копирования/вставки.
- 2D-спрайты — прямоугольники, не текстуры.

## 8. Как обновлять и не потерять проект (git)
Первый раз:
    git init
    printf '/target\n' > .gitignore
    git add -A
    git -c user.name="azur" -c user.email="azur@local" commit -m "Alpha 0.1"
    git tag -f v0.1.0-alpha

Когда всё работает:
    git add -A
    git -c user.name="azur" -c user.email="azur@local" commit -m "описание шага"

Откатиться к последнему коммиту:
    git checkout -- .

Посмотреть историю:
    git log --oneline -10

Бэкап папки:
    cp -r ~/Рабочий\ стол/ferria-engine ~/ferria-backup-$(date +%F)

Правило: один маленький шаг — один коммит. Тогда всегда можно вернуться.

## 9. Куда смотреть, если хочешь изменить
- Цвет/размер/имя объектов — scene.rs + инспектор в lib.rs.
- Добавить новый тип сущности — EntityKind в scene.rs, ветки в viewport.rs,
  кнопки в lib.rs, при необходимости геометрия в gpu.rs.
- Шейдеры/освещение — gpu.rs.
- UI редактора — lib.rs, settings_ui.rs, files.rs, code.rs.
- Настройки движка — ferria-core/src/lib.rs.
- Проекты/манифест/недавние — ferria-project/src/lib.rs.
- Lua — ferria-scripting/src/lib.rs + code.rs.
- Лаунчер/точка входа — ferria-runtime/src/main.rs.
- Окружение NixOS — shell.nix.

## 10. Шпаргалка команд
Запуск:
    nix-shell --run "cargo run -p ferria-runtime"
Сборка:
    nix-shell --run "cargo build -p ferria-runtime"
Проверка ошибок:
    nix-shell --run "cargo check -p ferria-runtime"
Запуск с OpenGL (если Vulkan капризничает):
    WGPU_BACKEND=gl nix-shell --run "cargo run -p ferria-runtime"
