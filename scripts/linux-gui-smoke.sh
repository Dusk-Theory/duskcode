#!/usr/bin/env bash
# Run a screenshot-feature build on private X11 and nested Wayland displays.
# Needs Xvfb, xauth, Openbox, Weston, dbus-run-session, ImageMagick and a Vulkan driver.
set -euo pipefail
binary=$(realpath "${1:?pass the path to duskcode-gui}")
out=$(realpath -m "${2:-target/linux-smoke}")
if [[ $binary == *.AppImage ]]; then
    unset DUSKCODE_RESOURCE_DIR
    export APPIMAGE_EXTRACT_AND_RUN=1
else
    export DUSKCODE_RESOURCE_DIR="$(cd "$(dirname "$0")/../resources" && pwd)"
fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export TMPDIR="$tmp"
unset WAYLAND_DISPLAY XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME XDG_STATE_HOME
steps='
    wait=2500;modal=none;chat;fake=chat;fake=next;wait=3200;shot=chat;
    file-hover;wait=950;shot=drag;file-exit;wait=950;shot=exit;
    key=tab;wait=950;expect-draft=Run the tests and fix whatever fails;shot=tab;
    hover=RING;wait=1200;shot=context;hover=680,310;wait=400;
    wheel=680,310,430;wait=850;shot=scroll;settings=appearance;wait=1000;shot=appearance;
    settings=usage;wait=1100;fake=usage;wait=800;shot=usage;quit'
for backend in x11 wayland; do
    # Weston reserves a 21px client decoration inset on each edge.
    ring=1114,830
    if [[ $backend == wayland ]]; then ring=1093,809; fi
    export DUSK_SHOTS="${steps/RING/$ring}"
    base="$tmp/$backend"
    export HOME="$base/home" XDG_RUNTIME_DIR="$base/run" DUSK_SHOT_DIR="$base/shots"
    export DUSK_TEST_XVFB_FRAME="$base/fb/Xvfb_screen0" XDG_SESSION_TYPE="$backend"
    mkdir -p "$HOME" "$base/fb" "$DUSK_SHOT_DIR" "$out/$backend"
    mkdir -m700 "$XDG_RUNTIME_DIR"
    timeout 75 xvfb-run -a -s "-screen 0 1680x1050x24 -nolisten tcp -fbdir $base/fb" dbus-run-session -- bash -ec '
        openbox >/dev/null 2>&1 &
        wm=$!
        trap "kill $wm || true" EXIT
        sleep .5
        if [[ $XDG_SESSION_TYPE == wayland ]]; then
            weston --backend=x11-backend.so --use-pixman --width=1540 --height=980 --socket=wayland-smoke --idle-time=0 --no-config &
            pid=$!
            trap "kill $pid $wm || true" EXIT
            export WAYLAND_DISPLAY=wayland-smoke
            unset DISPLAY
            for i in {1..100}; do
                [[ -S $XDG_RUNTIME_DIR/$WAYLAND_DISPLAY ]] && break
                sleep .05
            done
            [[ -S $XDG_RUNTIME_DIR/$WAYLAND_DISPLAY ]]
        fi
        "$1"
    ' smoke "$binary"
    for shot in chat drag exit tab context scroll appearance usage; do
        frame="$DUSK_SHOT_DIR/$shot.xwd"
        convert "$frame" "$out/$backend/$shot.png"
        colors=$(convert "$frame" -gravity center -crop 900x650+0+0 -format %k info:)
        if (( colors < 65 )); then
            echo "$backend blank frame at $shot. Check the Vulkan driver." >&2
            exit 1
        fi
    done
    for pair in 'chat drag' 'drag exit' 'exit tab' 'tab scroll' 'scroll appearance' 'appearance usage'; do
        read -r before after <<< "$pair"
        if cmp -s "$DUSK_SHOT_DIR/$before.xwd" "$DUSK_SHOT_DIR/$after.xwd"; then
            echo "$backend unchanged between $before and $after" >&2
            exit 1
        fi
    done
    echo "$backend smoke passed"
done
