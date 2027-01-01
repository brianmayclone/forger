#!/bin/sh
# Run only on a fresh X server, with no access to a physical display.
# Requires Xvfb, Openbox, xprop, xrandr and xdotool.
set -eu
cd "$(dirname "$0")/.."
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
home=$(mktemp -d)
trap 'rm -rf -- "$home"' EXIT
export HOME="$home" XDG_RUNTIME_DIR="$home" XDG_CONFIG_HOME="$home" XDG_CACHE_HOME="$home"
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET XAUTHORITY DBUS_SESSION_BUS_ADDRESS SESSION_MANAGER FORGER_SIZE FORGER_SCRIPT
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe LP_NUM_THREADS=2
export FORGER_TEST_DISPLAY=1 FORGER_TEST_KEYS=1
for size in 1440x900 5120x2880; do
    xvfb-run -a -s "-screen 0 ${size}x24 -nolisten tcp" sh -eu -c '
        openbox --sm-disable >"$HOME/wm.log" 2>&1 &
        wm=$!
        trap "kill $wm 2>/dev/null || true" EXIT
        for i in $(seq 100); do
            if xprop -root _NET_SUPPORTING_WM_CHECK | grep -q "window id"; then
                cargo test --locked -p forger_platform --features screen --test display
                exit 0
            fi
            sleep 0.05
        done
        cat "$HOME/wm.log"
        exit 1
    '
done
