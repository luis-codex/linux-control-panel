#!/usr/bin/env bash
# Hace las capturas del README: pone la barra en un sway sin pantalla, a escala 2, y la usa con un
# ratón y un teclado virtuales. Va con --demo y con un bus de D-Bus propio, como
# scripts/shoot-sway.sh: no toca la sesión ni enseña datos de nadie.
#
# Uso: scripts/screenshots.sh CARPETA          una captura de cada pieza, en los dos temas
#      scripts/screenshots.sh CARPETA film     graba un paseo por la barra: demo.webp
#   WALLPAPER=/ruta/fondo.jpg       fondo a usar (sin ella, el de assets/wallpapers)
#   BIN=/ruta/linux-control-panel   binario a usar (sin ella, el de target/debug)
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
OUT=${1:?uso: scripts/screenshots.sh CARPETA [film]}
MODE=${2:-stills}
[[ "$MODE" == stills || "$MODE" == film ]] || { echo "no entiendo «$MODE»: solo «film»" >&2; exit 2; }
BIN=${BIN:-$ROOT/target/debug/linux-control-panel}
POINTER=$ROOT/target/debug/examples/pointer
WALLPAPER=$(realpath "${WALLPAPER:-$ROOT/assets/wallpapers/aurora.jpg}")
# Medidas lógicas: la pantalla pinta el doble.
SIZE=1920x1080
for program in "$BIN" "$POINTER"; do
    [[ -x "$program" ]] || { echo "falta $program: corre cargo build --bins --examples" >&2; exit 1; }
done
for tool in sway swaymsg grim wtype hyprpaper dbus-daemon notify-send; do
    command -v "$tool" >/dev/null || { echo "falta $tool" >&2; exit 1; }
done

SCRATCH=$(mktemp -d "${TMPDIR:-/tmp}/lcp-shots.XXXXXX")
RUNTIME="$SCRATCH/runtime"
mkdir -m 700 "$RUNTIME"
mkdir -p "$OUT" "$SCRATCH/tmp" "$SCRATCH/config"
PIDS=()
cleanup() {
    for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null || true; done
    wait 2>/dev/null || true
    rm -rf "$SCRATCH"
}
trap cleanup EXIT

wait_for() {
    local deadline=$((SECONDS + $1))
    shift
    until "$@" >/dev/null 2>&1; do
        ((SECONDS < deadline)) || { echo "no llegó a tiempo: $*" >&2; exit 1; }
        sleep 0.1
    done
}

printf 'output HEADLESS-1 mode 3840x2160@60Hz scale 2\ndefault_border none\n' >"$SCRATCH/sway.conf"
env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE -u SWAYSOCK \
    XDG_RUNTIME_DIR="$RUNTIME" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 \
    sway -c "$SCRATCH/sway.conf" >"$SCRATCH/sway.log" 2>&1 </dev/null &
PIDS+=($!)
socket() { find "$RUNTIME" -maxdepth 1 -type s -name "$1" -print -quit | grep .; }
wait_for 10 socket 'wayland-*'
wait_for 10 socket 'sway-ipc.*.sock'
export XDG_RUNTIME_DIR="$RUNTIME"
WAYLAND_DISPLAY=$(basename "$(socket 'wayland-*')")
SWAYSOCK=$(socket 'sway-ipc.*.sock')
export WAYLAND_DISPLAY SWAYSOCK
unset DISPLAY HYPRLAND_INSTANCE_SIGNATURE

cat >"$SCRATCH/bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:path=$SCRATCH/bus</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
dbus-daemon --config-file="$SCRATCH/bus.conf" --nofork >"$SCRATCH/bus.log" 2>&1 &
PIDS+=($!)
wait_for 5 test -S "$SCRATCH/bus"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$SCRATCH/bus"

printf 'splash = false\nwallpaper {\n    monitor = *\n    path = %s\n    fit_mode = cover\n}\n' \
    "$WALLPAPER" >"$SCRATCH/hyprpaper.conf"
hyprpaper -c "$SCRATCH/hyprpaper.conf" >"$SCRATCH/hyprpaper.log" 2>&1 &
PIDS+=($!)
sleep 2

coproc MOUSE { "$POINTER" "$SIZE" serve; }
PIDS+=("$MOUSE_PID")
mouse() {
    local answer=
    echo "$*" >&"${MOUSE[1]}"
    read -r -t 10 answer <&"${MOUSE[0]}" || true
    [[ "$answer" == ok ]] || { echo "el ratón no hizo «$*»" >&2; exit 1; }
}
shoot() {
    sleep 1
    grim -o HEADLESS-1 "$OUT/$1.png"
    echo "$OUT/$1.png"
}
BAR_PID=
start_bar() {
    printf 'theme = "%s"\n' "$1" >"$SCRATCH/config/settings.toml"
    TMPDIR="$SCRATCH/tmp" "$BIN" --demo --bus "$DBUS_SESSION_BUS_ADDRESS" --wallpaper "$WALLPAPER" \
        --settings "$SCRATCH/config/settings.toml" >>"$SCRATCH/bar.log" 2>&1 &
    BAR_PID=$!
    PIDS+=("$BAR_PID")
    wait_for 20 "$BIN" state
    sleep 1
}
stop_bar() {
    "$BIN" quit
    wait "$BAR_PID" 2>/dev/null || true
}
toggle() { "$BIN" toggle "$1"; }

# Dónde cae cada cosa (ver scripts/shoot-sway.sh).
WIFI_NAME=(1684 86)
DARK_MODE=(1782 254)
CAPTURE=(1866 254)
DETAIL_BACK=(1603 75)
DESKTOP=(900 760)

# El paseo: lo que haría una persona con el ratón, fotograma a fotograma y con su puntero.
film() {
    local frames="$SCRATCH/frames" x=900 y=560
    command -v ffmpeg >/dev/null || { echo "falta ffmpeg" >&2; exit 1; }
    mkdir -p "$frames"
    # glide X Y PASOS: lleva el puntero hasta ahí, frenando al llegar.
    glide() {
        local step fromx=$x fromy=$y
        for ((step = 1; step <= $3; step++)); do
            read -r x y < <(awk -v a="$fromx" -v b="$1" -v c="$fromy" -v d="$2" -v t="$step" -v n="$3" \
                'BEGIN { e = 1 - (1 - t / n) ^ 3; printf "%d %d\n", a + (b - a) * e, c + (d - c) * e }')
            mouse move "$x" "$y"
        done
    }
    start_bar liquid-glass
    notify-send -a Correo "Lucía" "Te paso el acta de ayer"
    notify-send -a Mensajes "Ana" "¿Comemos juntos mañana?"
    notify-send -a Calendario "Reunión de equipo" "En 10 minutos · Sala 2"
    sleep 9
    mouse move "$x" "$y"
    # Cada fotograma lleva en el nombre cuándo se hizo: luego dura lo que duró.
    (
        trap 'exit 0' TERM
        while :; do
            grim -c -g "600,0 1320x742" -t jpeg -q 96 "$frames/$(date +%s%3N).jpg" || true
        done
    ) &
    local camera=$!
    PIDS+=("$camera")
    sleep 0.7
    glide 1750 20 12
    sleep 1.1
    glide 1742 434 9
    mouse drag 1742 434 1820 434
    x=1820 y=434
    sleep 0.6
    glide 1684 86 9
    mouse click 1684 86
    sleep 1.3
    glide 1603 75 6
    mouse click 1603 75
    sleep 0.8
    glide 1838 20 8
    sleep 1.5
    glide 1540 20 9
    sleep 1.7
    glide 999 20 12
    sleep 1.4
    glide 960 620 9
    sleep 0.5
    toggle spotlight
    sleep 0.5
    # De una vez: el teclado de wtype desaparece con cada orden, y con él la tecla siguiente.
    wtype -s 300 -d 150 pan -s 1100 -k BackSpace -k BackSpace -k BackSpace -s 150 -d 110 '200 + 10%' -s 300
    sleep 1.4
    toggle spotlight
    sleep 0.5
    kill "$camera"
    wait "$camera" 2>/dev/null || true
    stop_bar
    # La última puede haberse quedado a medias.
    rm -f "$(find "$frames" -name '*.jpg' | sort | tail -1)"
    find "$frames" -name '*.jpg' | sort | awk -F/ '
        { now = $NF; sub(/\.jpg$/, "", now); if (NR > 1) printf "duration %.3f\n", (now - before) / 1000
          printf "file \x27%s\x27\n", $0; before = now }' >"$SCRATCH/frames.txt"
    echo "fotogramas: $(grep -c ^file "$SCRATCH/frames.txt")"
    ffmpeg -v error -y -f concat -safe 0 -i "$SCRATCH/frames.txt" \
        -vf "fps=20,scale=1100:-2:flags=lanczos" -c:v libwebp_anim -quality 86 -compression_level 5 -loop 0 \
        "$OUT/demo.webp"
    ffmpeg -v error -y -f concat -safe 0 -i "$SCRATCH/frames.txt" \
        -vf "fps=30,scale=1760:-2:flags=lanczos,format=yuv420p" -c:v libx264 -crf 18 -preset slow -movflags +faststart \
        "$OUT/demo.mp4"
    ls -l "$OUT/demo.webp" "$OUT/demo.mp4"
}
if [[ "$MODE" == film ]]; then
    film
    exit 0
fi

for theme in liquid-glass vibrancy; do
    start_bar "$theme"
    mouse move "${DESKTOP[@]}"
    shoot "$theme-bar"
    for panel in control-center monitor workspaces system-menu; do
        # Las gráficas del monitor se llenan con una lectura cada dos segundos.
        toggle "$panel"
        shoot "$theme-$panel"
        toggle "$panel"
        sleep 0.4
    done
    toggle control-center
    sleep 0.6
    mouse click "${WIFI_NAME[@]}"
    shoot "$theme-wifi"
    mouse click "${DETAIL_BACK[@]}"
    sleep 0.6
    mouse click "${CAPTURE[@]}"
    shoot "$theme-capture"
    mouse click "${DETAIL_BACK[@]}"
    sleep 0.6
    toggle control-center
    sleep 0.4

    "$BIN" volume up
    "$BIN" volume up
    shoot "$theme-volume"
    sleep 1.5

    toggle spotlight
    wtype -s 400 pan -s 200
    shoot "$theme-spotlight"
    wtype -s 200 -k BackSpace -k BackSpace -k BackSpace '200 + 10%' -s 200
    shoot "$theme-calculator"
    toggle spotlight
    sleep 0.4

    notify-send -a Correo "Lucía" "Te paso el acta de ayer"
    notify-send -a Mensajes "Ana" "¿Comemos juntos mañana?"
    notify-send -a Calendario -A aplazar=Aplazar -A unirse=Unirme "Reunión de equipo" "En 10 minutos · Sala 2" >/dev/null &
    PIDS+=($!)
    shoot "$theme-banners"
    toggle notifications
    shoot "$theme-notifications"
    toggle notifications
    sleep 0.4

    toggle control-center
    sleep 0.6
    mouse click "${DARK_MODE[@]}"
    mouse move "${DESKTOP[@]}"
    shoot "$theme-control-center-light"
    stop_bar
done

# La demostración, con todas las piezas a la vez, llena la pantalla.
for theme in liquid-glass vibrancy; do
    printf 'theme = "%s"\n' "$theme" >"$SCRATCH/config/settings.toml"
    "$BIN" demo --wallpaper "$WALLPAPER" --settings "$SCRATCH/config/settings.toml" >>"$SCRATCH/bar.log" 2>&1 &
    DEMO_PID=$!
    PIDS+=("$DEMO_PID")
    sleep 3
    shoot "$theme-demo"
    mouse click "${DARK_MODE[@]}"
    mouse move "${DESKTOP[@]}"
    shoot "$theme-demo-light"
    kill "$DEMO_PID"
    wait "$DEMO_PID" 2>/dev/null || true
done
