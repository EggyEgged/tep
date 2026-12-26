#!/bin/bash
set -eu
unset DISPLAY WAYLAND_DISPLAY
export HOME="$PWD/target/dev6/winehome" WINEPREFIX="$PWD/target/dev6/wine" WINEDEBUG=-all WINEDLLOVERRIDES='winemenubuilder.exe=d'
mkdir -p "$HOME"
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share" XDG_CACHE_HOME="$HOME/.cache"
export TEP_HOME='C:\tep-dev'
exe=target/x86_64-pc-windows-gnu/release/tep.exe
wine "$exe" version
wine "$exe" check examples/hello.tep
wine "$exe" interpret examples/add.tep
wine "$exe" toolchain install 0.9.0-dev.6
wine 'C:\tep-dev\bin\tep.exe' toolchain verify
wine 'C:\tep-dev\bin\tep.exe' interpret examples/hello.tep
wine "$exe" toolchain uninstall
