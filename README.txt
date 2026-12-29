I hate my engine; I’m tired, boss.

nix-shell --run "cargo run -p ferria-runtime"
nix-shell --run "cargo run -p ferria-runtime"

cat > README.md << 'EOF'
# Ferria Engine — Alpha 0.1

2D/3D движок и редактор на Rust (wgpu, egui, LuaJIT).

Запуск (NixOS):
    nix-shell --run "cargo run -p ferria-runtime"

Полная документация: [DOCS.md](DOCS.md)

Статус: Alpha 0.1 — фундамент (лаунчер, проекты, Scene Graph, 2D/3D GPU-вьюпорт,
гизмо, файлы, код, LuaJIT-консоль). Ассеты, Play/Stop и связка Lua со сценой — дальше.
EOF
