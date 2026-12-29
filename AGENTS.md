# Ferria Engine — инструкция для ИИ-ассистентов

## Что это
2D/3D движок и редактор на Rust (wgpu, egui, mlua/LuaJIT).
Workspace из крейтов, Alpha 0.2.

## Как запускать (NixOS)
    nix-shell --run "cargo run -p ferria-runtime"
Проверка компиляции:
    nix-shell --run "cargo check -p ferria-runtime"
Чистый лог:
    RUST_LOG=warn nix-shell --run "cargo run -p ferria-runtime"

## Архитектура (крейты)
- ferria-core      — настройки движка, HotKeys, пути к конфигу
- ferria-project   — проекты, манифест, список недавних
- ferria-scripting — LuaJIT через mlua (print, ferria.log)
- ferria-editor    — редактор: UI, Scene Graph, viewport, GPU, файлы, код
- ferria-runtime   — точка входа: лаунчер + переключение экранов
- ferria-platform  — задел на окно/ввод (пока пусто)
- ferria-render    — задел на отдельный рендер (пока пусто)

## Карта ferria-editor/src
- lib.rs         — верхняя панель, вкладки, дерево иерархии, инспектор, склейка
- scene.rs       — Entity/Transform/Scene: world_matrix, репарент, undo-снимки, копирование
- viewport.rs    — камера, ввод, гизмо Move/Rotate/Scale, 2D/3D отрисовка
- gpu.rs         — wgpu: шейдеры, пайплайны, буферы, CallbackTrait
- files.rs       — вкладка «Файлы»: проводник, создание, переименование, undo
- code.rs        — вкладка «Код»: просмотр, запуск Lua, открытие во внешнем редакторе
- settings_ui.rs — окна настроек движка (вкладки) и проекта
- hotkeys.rs     — парсинг/захват сочетаний, список действий

## Форматы файлов проекта
ferria.project.json  — name, dimension(2d|3d), default_language, renderer
scenes/main.scene.json — version, dimension, next_id, selected_id, entities[]
scripts/*.lua|rs|cpp  — скрипты
assets/               — будущие ассеты

## Правила для ИИ
- Меняем МАЛЕНЬКИМИ шагами, по одному файлу/фиче за раз.
- Файл ≤ 300 строк. Если больше — разбить на модули.
- Публичные типы/функции не менять без явной просьбы.
- Комментарии короткие, только там, где неочевидно.
- Всегда проверять сборку: cargo check -p ferria-runtime.
- Не переписывать файл целиком, если нужна правка в 1–2 строки.

## Ограничения Alpha 0.2
- Нет текстур/мешей/звука, нет Play/Stop, Lua пока только пишет в консоль.
- Встроенного редактора кода нет: только просмотр + внешний (VS Code/Neovim/Helix).
- OpenGL/Vulkan на старте: WGPU_BACKEND=gl|vulkan.

## Документация
- DOCS.md — полная карта проекта и шпаргалка команд
- README.md — короткая шапка
- AGENTS.md — этот файл
