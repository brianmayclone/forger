#!/bin/sh
# Plays a script of input (see crates/platform/src/script.rs) on an invisible
# screen with Mesa's software OpenGL. Uses no graphics card, no sound device
# and not the saved games of the user.
#
# If HANDS names a second script, its input comes through the X server.
#
#   tools/play.sh SCRIPT OUTPUT-FOLDER [arguments of the game]
set -eu
script=$(realpath "$1"); mkdir -p "$2"; out=$(realpath "$2"); shift 2
root=$(realpath "$(dirname "$0")/..")
game=${FORGER:-$root/target/release/forger}
export HOME="${FORGER_HOME:-$out/home}" FORGER_SCRIPT="$script" FORGER_DATA="${FORGER_DATA:-$root/data}"
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe LP_NUM_THREADS="${LP_NUM_THREADS:-4}"
export __GLX_VENDOR_LIBRARY_NAME=mesa
[ -e /usr/share/glvnd/egl_vendor.d/50_mesa.json ] && export __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json
# Vulkan would find a real card by itself: only the software driver, or none.
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
unset VK_ICD_FILENAMES VK_ADD_DRIVER_FILES
unset WAYLAND_DISPLAY WAYLAND_SOCKET DISPLAY
mkdir -p "$HOME"
export HANDS="${HANDS:+$(realpath "$HANDS")}" TOOLS="$root/tools"
printf 'pcm.!default { type null }\nctl.!default { type null }\n' > "$out/no-sound.conf"
export ALSA_CONFIG_PATH="$out/no-sound.conf"
cd "$out"
exec timeout "${SECONDS_MAX:-120}" xvfb-run -a -s "-screen 0 ${SCREEN:-1280x800x24} -nolisten tcp" \
    sh -c 'if [ -n "$HANDS" ]; then python3 "$TOOLS/hands.py" "$HANDS" & fi; exec "$@"' game "$game" "$@"
