#!/usr/bin/env bash
# Run under a fresh Xvfb display. Verify a mapped native window, not just a live process.
set -euo pipefail
export LC_ALL=C
program=${1:-target/release/processcraft}
[[ -x $program ]] || { echo "Missing desktop executable: $program" >&2; exit 1; }
sandbox=$(mktemp -d)
pid=
cleanup() {
    if [[ -n $pid ]]; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    fi
    rm -rf -- "$sandbox"
}
trap cleanup EXIT
export HOME="$sandbox/home" XDG_RUNTIME_DIR="$sandbox/runtime" XDG_CONFIG_HOME="$sandbox/config"
export XDG_DATA_HOME="$sandbox/data" XDG_CACHE_HOME="$sandbox/cache" XDG_STATE_HOME="$sandbox/state"
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME"
unset WAYLAND_DISPLAY
export LIBGL_ALWAYS_SOFTWARE=1

"$program" >"$sandbox/desktop.log" 2>&1 &
pid=$!
for ((i=0; i<100; i++)); do
    kill -0 "$pid" 2>/dev/null || break
    if xwininfo -name ProcessCraft 2>/dev/null | grep -F 'Map State: IsViewable'; then
        # Give the first frame a chance to fail after window creation.
        sleep 1
        if kill -0 "$pid" 2>/dev/null; then
            echo 'ProcessCraft desktop opened on X11.'
            exit 0
        fi
        break
    fi
    sleep 0.2
done
cat "$sandbox/desktop.log" >&2
echo 'The ProcessCraft desktop did not stay visible.' >&2
exit 1
