{ pkgs ? import <nixpkgs> {} }:

pkgs.mkShell {
  buildInputs = with pkgs; [
    cargo rustc pkg-config
    wayland libdecor libxkbcommon
    libGL vulkan-loader
    libx11 libxcursor libxi libxrandr
    vulkan-tools
  ];

  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (with pkgs; [
    wayland libdecor libxkbcommon
    libGL vulkan-loader
    libx11 libxcursor libxi libxrandr
  ]);

  # Явно указываем Vulkan-загрузчику, где лежит ICD NVIDIA
  # VK_ICD_FILENAMES = "/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.json";
  # VK_DRIVER_FILES = "/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.json";

  shellHook = ''
    # Подмешиваем системные драйверы NVIDIA (libGLX_nvidia, libcuda и т.д.)
    export LD_LIBRARY_PATH="/run/opengl-driver/lib:$LD_LIBRARY_PATH"
  '';
}
