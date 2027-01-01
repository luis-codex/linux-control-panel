#!/usr/bin/env bash
# Pone la barra en un sway sin pantalla y la usa como una persona, con un ratón y un teclado
# virtuales. Tras cada paso le pregunta a la barra qué enseña (`linux-control-panel state`) y
# falla si no es lo esperado; además guarda capturas. Con una ventana de prueba (wev) comprueba
# qué clics y qué teclas llegan a lo que hay debajo de los paneles.
#
# No toca la sesión real: sway corre con WLR_BACKENDS=headless y su propio XDG_RUNTIME_DIR, la
# barra va con --demo (servicios en memoria) y lo que guarda cae en una carpeta temporal. Las
# notificaciones van por un bus de D-Bus propio de la prueba: en el de la sesión no se toca nada.
#
# Uso: scripts/shoot-sway.sh CARPETA
#   WALLPAPER=/ruta/fondo.jpg       fondo a usar (sin ella, uno generado)
#   BIN=/ruta/linux-control-panel   binario a probar (sin ella, el de target/debug)
#   RATE=100                        refresco de la pantalla de prueba, en Hz (sin ella, 60)
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
OUT=${1:?uso: scripts/shoot-sway.sh CARPETA}
BIN=${BIN:-$ROOT/target/debug/linux-control-panel}
POINTER=$ROOT/target/debug/examples/pointer
SIZE=1920x1080
RATE=${RATE:-60}
[[ "$RATE" =~ ^[1-9][0-9]{1,2}$ ]] || { echo "RATE=$RATE no es un refresco en Hz" >&2; exit 1; }
[[ -x "$BIN" ]] || { echo "falta $BIN: corre cargo build" >&2; exit 1; }
[[ -x "$POINTER" ]] || { echo "falta $POINTER: corre cargo build --examples" >&2; exit 1; }
for tool in sway swaymsg grim slurp wtype jq file wev stdbuf dbus-daemon notify-send busctl; do
    command -v "$tool" >/dev/null || { echo "falta $tool" >&2; exit 1; }
done

SCRATCH=$(mktemp -d "${TMPDIR:-/tmp}/lcp-sway.XXXXXX")
RUNTIME="$SCRATCH/runtime"
mkdir -m 700 "$RUNTIME"
mkdir -p "$OUT" "$SCRATCH/tmp"
SWAY_PID=
BAR_PID=
PAPER_PID=
WEV_PID=
MOUSE_PID=
BUS_PID=
cleanup() {
    for pid in "$MOUSE_PID" "$WEV_PID" "$BAR_PID" "$PAPER_PID" "$SWAY_PID" "$BUS_PID"; do
        [[ -z "$pid" ]] || kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    rm -rf "$SCRATCH"
}
trap cleanup EXIT

# wait_for SEGUNDOS COMANDO...: repite COMANDO hasta que funcione.
wait_for() {
    local deadline=$((SECONDS + $1))
    shift
    until "$@" >/dev/null 2>&1; do
        ((SECONDS < deadline)) || return 1
        sleep 0.2
    done
}

printf 'output HEADLESS-1 mode %s@%sHz scale 1\ndefault_border none\n' "$SIZE" "$RATE" \
    >"$SCRATCH/sway.conf"
env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE -u SWAYSOCK \
    XDG_RUNTIME_DIR="$RUNTIME" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 \
    sway -c "$SCRATCH/sway.conf" >"$SCRATCH/sway.log" 2>&1 </dev/null &
SWAY_PID=$!

wayland_socket() { find "$RUNTIME" -maxdepth 1 -type s -name 'wayland-*' -print -quit | grep .; }
wait_for 10 wayland_socket || { tail -20 "$SCRATCH/sway.log" >&2; exit 1; }
export XDG_RUNTIME_DIR="$RUNTIME"
WAYLAND_DISPLAY=$(basename "$(wayland_socket)")
SWAYSOCK=$(find "$RUNTIME" -maxdepth 1 -type s -name 'sway-ipc.*.sock' -print -quit)
export WAYLAND_DISPLAY SWAYSOCK
unset DISPLAY HYPRLAND_INSTANCE_SIGNATURE

# Un bus de D-Bus solo para esta prueba, sin servicios que se arranquen solos. Desde aquí todo lo
# que corre (la barra, notify-send, busctl) habla por él y no por el de la sesión: la barra atiende
# en él las notificaciones sin quitárselas a nadie.
BUS_ADDRESS="unix:path=$SCRATCH/bus"
cat >"$SCRATCH/bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>$BUS_ADDRESS</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
dbus-daemon --config-file="$SCRATCH/bus.conf" --nofork >"$SCRATCH/bus.log" 2>&1 &
BUS_PID=$!
wait_for 5 test -S "$SCRATCH/bus" || { cat "$SCRATCH/bus.log" >&2; exit 1; }
export DBUS_SESSION_BUS_ADDRESS="$BUS_ADDRESS"

# El fondo del escritorio, si hay con qué ponerlo: así el cristal de los paneles, que mira la
# pantalla, tiene delante lo mismo que en una sesión de verdad.
if [[ -n "${WALLPAPER:-}" ]] && command -v hyprpaper >/dev/null; then
    printf 'splash = false\nwallpaper {\n    monitor = *\n    path = %s\n    fit_mode = cover\n}\n' \
        "$WALLPAPER" >"$SCRATCH/hyprpaper.conf"
    hyprpaper -c "$SCRATCH/hyprpaper.conf" >"$SCRATCH/hyprpaper.log" 2>&1 &
    PAPER_PID=$!
    sleep 1.5
    if ! kill -0 "$PAPER_PID" 2>/dev/null; then
        PAPER_PID=
        echo "aviso: hyprpaper no arrancó aquí; el escritorio queda liso"
    fi
fi

SETTINGS="$SCRATCH/config/settings.toml"
SHOTS="$SCRATCH/tmp/linux-control-panel-demo"
BAR=("$BIN" --demo --bus "$BUS_ADDRESS" --settings "$SETTINGS")
if [[ -n "${WALLPAPER:-}" ]]; then BAR+=(--wallpaper "$WALLPAPER"); else BAR+=(--generated); fi
start_bar() {
    TMPDIR="$SCRATCH/tmp" "${BAR[@]}" >>"$SCRATCH/bar.log" 2>&1 &
    BAR_PID=$!
    wait_for 20 "$BIN" state || { echo "FALLO: la barra no arrancó" >&2; cat "$SCRATCH/bar.log" >&2; exit 1; }
    sleep 1 # deja pintar el primer cuadro
}

CHECKS=0
fail() {
    echo "FALLO: $*" >&2
    echo "--- estado: $("$BIN" state 2>&1)" >&2
    echo "--- avisos de la barra" >&2
    cat "$SCRATCH/bar.log" >&2
    exit 1
}
field() { "$BIN" state | tr ' ' '\n' | sed -n "s/^$1=//p"; }
is() { [[ "$(field "$1")" == "$2" ]]; }
# expect CLAVE VALOR QUÉ: espera a que la barra diga CLAVE=VALOR.
expect() {
    wait_for 4 is "$1" "$2" || fail "$3: esperaba $1=$2 y es $1=$(field "$1")"
    CHECKS=$((CHECKS + 1))
    echo "ok  $3 ($1=$2)"
}
passed() {
    CHECKS=$((CHECKS + 1))
    echo "ok  $*"
}
shoot() {
    sleep 0.8
    grim -o HEADLESS-1 "$OUT/$1.png"
}
# El ratón es uno solo para toda la sesión, como el de verdad: el puntero se queda donde se
# dejó. Cada orden espera a que el ratón conteste que ya la hizo.
coproc MOUSE { "$POINTER" "$SIZE" serve; }
mouse() {
    local answer=
    echo "$*" >&"${MOUSE[1]}"
    read -r -t 10 answer <&"${MOUSE[0]}" || true
    [[ "$answer" == ok ]] || fail "el ratón no hizo «$*»"
}
# Tras cada gesto, la pausa de una persona: da tiempo a que aparezca lo que el gesto abre.
move() { mouse move "$1" "$2"; }
click() {
    mouse click "$1" "$2"
    sleep 0.35
}
drag() {
    mouse drag "$1" "$2" "$3" "$4"
    sleep 0.35
}
# still SEGUNDOS CLAVE VALOR QUÉ: pasado ese tiempo, la barra sigue diciendo CLAVE=VALOR.
still() {
    sleep "$1"
    is "$2" "$3" || fail "$4: esperaba $2=$3 y es $2=$(field "$2")"
    CHECKS=$((CHECKS + 1))
    echo "ok  $4 ($2=$3)"
}
# fluid QUÉ: el último movimiento se pintó al ritmo de la pantalla. La barra cuenta en «motion»
# sus fotogramas, los ms que duró, la peor espera entre dos y lo que más costó preparar uno. A
# 60 Hz toca un fotograma cada 16,7 ms. Se mira la media, con un tercio de margen, y no la peor
# espera: un tirón suelto es de la máquina, no de la barra. Con el tope de 30 por segundo que
# GPUI pone a las ventanas sin teclado, la media sale el doble.
moved() { [[ "$(field motion)" != none ]]; }
fluid() {
    local motion frames span rest mean
    wait_for 4 moved || fail "$1: la barra no cuenta ningún movimiento"
    motion=$(field motion)
    IFS=/ read -r frames span rest <<<"$motion"
    ((frames > 5)) || fail "$1: un movimiento de $frames fotogramas (motion=$motion)"
    # En décimas de ms: la media medida y lo que toca a este refresco más un tercio.
    mean=$((span * 10 / (frames - 1)))
    ((mean <= 13333 / RATE)) \
        || fail "$1: un fotograma cada $((mean / 10)) ms de media a $RATE Hz (motion=$motion)"
    CHECKS=$((CHECKS + 1))
    echo "ok  $1 (motion=$motion)"
}
# Una aplicación cualquiera manda un aviso: los argumentos son los de notify-send.
notify() { notify-send "$@"; }
# gone PID: ese proceso ya acabó.
gone() { ! kill -0 "$1" 2>/dev/null; }
# Una ventana cualquiera bajo los paneles: wev escribe cada cosa que le llega.
window_open() { swaymsg -t get_tree | jq -e '.. | select(.app_id? == "wev")'; }
start_window() {
    stdbuf -oL wev >"$SCRATCH/wev.log" 2>&1 &
    WEV_PID=$!
    wait_for 8 window_open || fail "la ventana de prueba (wev) no se abrió"
    sleep 0.5
}
stop_window() {
    kill "$WEV_PID" 2>/dev/null || true
    wait "$WEV_PID" 2>/dev/null || true
    WEV_PID=
    sleep 0.5
}
got() { grep -c "$1" "$SCRATCH/wev.log" || true; }
clicks() { got 'wl_pointer\] button:.*pressed'; }
keys() { got 'wl_keyboard\] key:.*pressed'; }
# El teclado virtual de wtype aparece y desaparece con cada orden: la pausa (-s) da tiempo a
# que la barra reciba el teclado y su mapa antes de la tecla.
press() { wtype -s 400 "$@" -s 200; }

# Dónde cae cada cosa en una pantalla de 1920x1080 (ver src/domain/layout.rs). Si la
# disposición cambia, el paso que falle dice qué punto revisar.
LOGO=(26 20)
# Los espacios, en el centro de la barra: con los tres de la demostración, sus números y el botón
# de la vista. Debajo, la miniatura del tercero.
SPACE_1=(917 20)
SPACE_2=(941 20)
OVERVIEW=(999 20)
MINIATURE_3=(1172 110)
SEARCH=(1718 20)
CONTROL_CENTER=(1750 20)
# Con «No molestar» puesto, la luna que sale junto a la hora corre los iconos a la izquierda.
CONTROL_CENTER_QUIET=(1732 20)
WIFI=(1614 86)
BLUETOOTH=(1782 86)
PLAY=(1656 266)
# «No molestar», con nombre, y debajo dos botones redondos: el modo oscuro y la captura.
QUIET=(1824 170)
DARK_MODE=(1782 254)
CAPTURE=(1866 254)
# La voz, que hace Hex: «Dictado» y «Reunión», dos píldoras como la de «No molestar». Debajo, el
# sonido.
DICTATION=(1656 338)
MEETING=(1824 338)
MUTE=(1610 434)
VOLUME_45=(1742 434)
VOLUME_80=(1820 434)
# El detalle de un control ocupa el sitio del panel. Arriba, la flecha de volver y su
# interruptor; debajo, sus renglones (ver src/domain/layout/detail.rs).
WIFI_NAME=(1684 86)
BLUETOOTH_NAME=(1852 86)
DETAIL_BACK=(1603 75)
DETAIL_SWITCH=(1867 75)
BAR_SOUND=(1622 20)
BAR_WIFI=(1686 20)
# Las redes de la demostración: dos conocidas y, plegadas, una abierta y dos con contraseña.
NET_1=(1740 146)
NET_2=(1740 186)
OTHERS=(1740 224)
NET_OPEN=(1740 262)
# Con tres conocidas todo lo de debajo baja un renglón.
OTHERS_LOWER=(1740 264)
NET_LOCKED=(1740 302)
# Los dispositivos Bluetooth emparejados: el segundo.
DEVICE_2=(1740 186)
# En el del sonido, el deslizador y, debajo, las salidas y las entradas.
DETAIL_VOLUME_45=(1742 120)
DETAIL_VOLUME_80=(1820 120)
OUTPUT_2=(1740 226)
INPUT_2=(1740 372)
# En el de captura, dos filas de botones: qué capturar y qué grabar. Mientras se graba, en la
# barra hay un botón más, con lo que lleva la grabación, que la para.
SHOT_SCREEN=(1637 167)
SHOT_REGION=(1740 167)
SHOT_WINDOW=(1843 167)
RECORD_SCREEN=(1637 275)
# Debajo, con qué se graba: la calidad y los fotogramas por segundo, que se eligen de una fila
# de botones, y dos interruptores para el sonido del equipo y el micrófono.
QUALITY_MEDIA=(1702 362)
QUALITY_ULTRA=(1858 362)
FPS_30=(1774 402)
RECORD_SYSTEM_AUDIO=(1867 442)
RECORD_MICROPHONE=(1867 482)
# El botón de parar la grabación sale a la izquierda de las cifras del monitor, cuyo centro dice
# la barra: de él a su centro hay 98 px.
BAR_RECORDING_BEFORE_SPOT=98
# Mientras se dicta sale ahí también un micrófono naranja: solo, a 82 px de ese centro; con la
# pantalla grabándose, a la izquierda de su botón, a 146 px. La reunión no lleva botón.
BAR_DICTATION_BEFORE_SPOT=82
BAR_DICTATION_BESIDE_RECORDING=146
VIBRANCY=(140 162)
BAR_BACKGROUND=(140 245)
# Debajo, el monitor del equipo, que se pone y se quita. Entre él y «Salir» están Reiniciar y
# Apagar: aquí no se pulsan nunca.
MENU_MONITOR=(140 280)
MENU_QUIT=(140 398)
# La fecha y la hora, de las que cuelga el centro de notificaciones. Los avisos asoman en la
# columna del panel de control (ver src/domain/layout/notices.rs): el primero, su aspa y el
# segundo botón de uno sin cuerpo. Debajo, el título del centro, que va suelto, su «Borrar
# todo» y, con dos avisos de una misma aplicación, el que se ve de los dos.
CLOCK=(1838 20)
BANNER=(1740 78)
# El volumen que asoma: abajo, en el centro de la pantalla (src/domain/layout/hud.rs).
HUD=(960 898)
BANNER_CLOSE=(1881 63)
BANNER_BUTTON_2=(1817 113)
CENTER_TITLE=(1660 66)
CENTER_CLEAR=(1856 66)
CENTER_FIRST=(1740 130)
DESKTOP=(900 760)
BAR_GAP=(600 20)

VERSION=$("$BIN" --version)
[[ "$VERSION" =~ ^linux-control-panel\ [0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "«--version» dice «$VERSION»"
passed "«--version» dice la versión: $VERSION"

start_bar
expect panels none "la barra arranca sin paneles abiertos"
STRIP=$(swaymsg -t get_workspaces -r | jq -c '.[0].rect')
[[ "$STRIP" == '{"x":0,"y":34,"width":1920,"height":1046}' ]] \
    || fail "la barra no reserva sus 34 px: a las ventanas les queda $STRIP"
passed "la barra reserva su franja: a las ventanas les queda $STRIP"
shoot 1-barra

# El volumen asoma abajo, en el centro, cuando cambia sin que nadie mueva su deslizador. Aquí lo
# cambia la orden que hacen sus teclas; el segundo toque le alarga el momento para la captura.
expect hud no "con el volumen quieto no asoma"
VOLUME=$(field volume)
"$BIN" volume up
expect hud yes "un toque a la tecla de subir el volumen lo enseña"
expect volume "$((VOLUME + 5))" "y lo sube cinco puntos"
fluid "que aparece al ritmo de la pantalla"
"$BIN" volume up
expect volume "$((VOLUME + 10))" "otro toque, otros cinco"
shoot 1b-volumen
# Dónde asoma: lo que cambió en pantalla desde la captura anterior cae abajo y en el centro. La
# franja de la barra no se mira: su reloj cambia solo.
if command -v magick >/dev/null; then
    BOX=$(magick "$OUT/1-barra.png" "$OUT/1b-volumen.png" -crop 1920x1046+0+34 +repage \
        -compose difference -composite -colorspace gray -threshold 6% -format '%@' info:)
    IFS='x+' read -r BOX_W BOX_H BOX_X BOX_Y <<<"$BOX"
    ACROSS=$((BOX_X + BOX_W / 2))
    DOWN=$((BOX_Y + BOX_H / 2 + 34))
    ((ACROSS >= HUD[0] - 12 && ACROSS <= HUD[0] + 12 && DOWN >= HUD[1] - 24 && DOWN <= HUD[1] + 24)) \
        || fail "el volumen no asoma abajo y en el centro: lo que cambió en pantalla es $BOX"
    passed "asoma abajo, en el centro de la pantalla: lo que cambió es $BOX"
else
    echo "aviso: sin magick no se mira dónde asoma el volumen"
fi
"$BIN" volume mute
expect muted yes "la tecla de silenciar lo silencia"
"$BIN" volume mute
expect muted no "y le devuelve la voz"
"$BIN" volume down
"$BIN" volume down
expect volume "$VOLUME" "bajarlo dos veces lo deja como estaba"
wait_for 4 is hud no || fail "el volumen que asoma no se fue solo: hud=$(field hud)"
passed "pasado su momento se va solo"

# Con solo el puntero.
move "${CONTROL_CENTER[@]}"
expect panels control-center "posar el puntero en su icono abre el panel de control"
expect hold hover "y lo sostiene el puntero, sin clic"
fluid "y aparece al ritmo de la pantalla, con el puntero quieto en la barra"
shoot 2-panel-con-el-puntero
"$BIN" volume up
expect volume "$((VOLUME + 5))" "con el panel de control abierto la tecla sube el volumen igual"
still 0.5 hud no "pero no asoma nada: su deslizador ya lo enseña"
"$BIN" volume down
expect volume "$VOLUME" "y la de bajar lo devuelve"
move "${WIFI[@]}"
still 0.7 panels control-center "bajar del icono al panel no lo cierra"
click "${WIFI[@]}"
expect wifi off "sus controles responden: un clic apaga el Wi-Fi"
click "${WIFI[@]}"
expect wifi on "y otro lo enciende"
move "${DESKTOP[@]}"
expect panels none "al irse el puntero se cierra solo"
move "${CONTROL_CENTER[@]}"
expect panels control-center "y se vuelve a abrir al volver"
shoot 2b-reabierto-enseguida
move "${LOGO[@]}"
expect panels system-menu "por la barra se pasa al menú del sistema sin esperar"
move "${DESKTOP[@]}"
expect panels none "que también se cierra al irse"
mouse move "${CONTROL_CENTER[@]}"
mouse move "${DESKTOP[@]}"
still 0.6 panels none "cruzar la barra sin pararse no abre nada"
move "${SEARCH[@]}"
still 0.6 panels none "la lupa no se abre con solo pasar: pide un clic"
move "${DESKTOP[@]}"

# El monitor del equipo: cuatro cifras en la barra y, al posar el puntero, la pieza que las cuenta
# con más detalle. Dónde quedan las cifras depende de lo que ocupe lo demás de la barra: lo dice
# ella en «spot», la x de su centro.
expect monitor yes "la barra lleva el monitor del equipo"
expect vitals CPU:12,RAM:63,GPU:8,SSD:50 "y dice sus cuatro cifras: procesador, memoria, gráfica y disco"
expect charts cpu:61,memory:61,gpu:61 "y lleva sus tres gráficas llenas: los dos últimos minutos"
SPOT=$(field spot)
[[ "$SPOT" =~ ^[0-9]+$ ]] || fail "la barra no dice dónde pintó las cifras del monitor (spot=$SPOT)"
passed "y dónde las pintó: su centro cae en x=$SPOT"
move "$SPOT" 20
expect panels monitor "posar el puntero en las cifras abre el monitor"
expect hold hover "que sostiene el puntero, sin clic"
shoot 2e-monitor
fluid "y apareció al ritmo de la pantalla, con sus tres gráficas"
move "$SPOT" 200
still 0.7 panels monitor "bajar de las cifras a su pieza no la cierra"
move "${DESKTOP[@]}"
expect panels none "y al irse el puntero se cierra sola"

# Los espacios de trabajo.
expect space 1 "la barra sabe en qué espacio está"
expect spaces 1,2,3 "y cuáles hay"
move "${SPACE_2[@]}"
expect panels workspaces "posar el puntero en los espacios abre su vista"
expect previews 6 "con la imagen de cada ventana"
shoot 2c-espacios
move "${MINIATURE_3[@]}"
still 0.7 panels workspaces "bajar a las miniaturas no la cierra"
click "${MINIATURE_3[@]}"
expect space 3 "pulsar una miniatura lleva a ese espacio"
expect panels none "y cierra la vista"
move "${DESKTOP[@]}"
click "${SPACE_1[@]}"
expect space 1 "pulsar su número en la barra también lleva a él"
still 0.6 panels none "sin que la vista se abra con el puntero aún encima"
shoot 2d-espacio-elegido
move "${DESKTOP[@]}"
click "${OVERVIEW[@]}"
expect panels workspaces "el botón de la vista la abre"
expect hold pinned "y la deja fija"
click "${OVERVIEW[@]}"
expect panels none "otro clic en él la cierra"
"$BIN" toggle workspaces
expect panels workspaces "la orden «toggle workspaces» la abre"
"$BIN" toggle workspaces
expect panels none "y la misma orden la cierra"
move "${DESKTOP[@]}"

# Los avisos de las aplicaciones.
expect notices 0 "la barra arranca sin avisos"
notify -a Mensajes -t 4000 "Ana" "¿Comemos juntos mañana?"
expect banners 1 "el aviso de una aplicación asoma bajo la barra"
expect notices 1 "y queda guardado"
shoot 2e-aviso
move "${BANNER[@]}"
still 5 banners 1 "con el puntero encima no se va, aunque se le acabe el tiempo"
move "${DESKTOP[@]}"
expect banners 0 "y poco después de soltarlo se recoge solo"
expect notices 1 "sin dejar de estar guardado"
notify --action=install=Instalar --action=later="Más tarde" -a Actualizaciones \
    "Hay 12 actualizaciones" >"$SCRATCH/action.log" &
ASKING=$!
expect banners 1 "un aviso con botones asoma"
shoot 2f-aviso-con-botones
click "${BANNER_BUTTON_2[@]}"
expect banners 0 "pulsar uno de sus botones lo quita"
wait_for 5 gone "$ASKING" || fail "la aplicación sigue esperando la respuesta a su aviso"
[[ "$(cat "$SCRATCH/action.log")" == later ]] \
    || fail "a la aplicación le llegó «$(cat "$SCRATCH/action.log")» y no «later»"
passed "y a su aplicación le llega qué botón fue: later"
expect notices 1 "el aviso atendido ya no está guardado"
notify --wait -a Calendario "Reunión de equipo" "En 10 minutos · Sala 2" &
WAITING=$!
expect banners 1 "otro aviso asoma"
click "${BANNER_CLOSE[@]}"
expect banners 0 "su aspa lo quita"
wait_for 5 gone "$WAITING" || fail "la aplicación no se enteró de que su aviso se cerró"
passed "y su aplicación se entera de que se cerró"
SAME=$(notify -p -a Descargas "Descargando" "informe-anual.pdf")
expect banners 1 "un aviso de algo en marcha asoma"
notify -r "$SAME" -a Descargas "Descarga completa" "informe-anual.pdf"
still 0.6 banners 1 "su versión nueva lo sustituye: no añade otro"
expect notices 2 "ni bajo la barra ni en lo guardado"
busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
    org.freedesktop.Notifications CloseNotification u "$SAME" >/dev/null
expect banners 0 "y la aplicación lo puede retirar"
expect notices 1 "también de lo guardado"

# Su centro, que cuelga de la fecha.
notify -a Calendario "Reunión de equipo" "En 10 minutos · Sala 2"
expect banners 1 "con un aviso asomando"
move "${CLOCK[@]}"
expect panels notifications "posar el puntero en la fecha abre el centro de notificaciones"
expect banners 0 "que recoge lo que asomaba"
expect notices 2 "y enseña lo guardado"
shoot 2g-centro-de-notificaciones
notify -a Mensajes "Ana" "Te mando la dirección."
expect notices 3 "con el centro abierto, lo que llega aparece en él"
still 0.5 banners 0 "y no asoma bajo la barra"
move "${CENTER_TITLE[@]}"
still 0.7 panels notifications "bajar de la fecha al centro no lo cierra"
expect piles 1 "dos avisos de una misma aplicación van juntos: se ve el último"
click "${CENTER_FIRST[@]}"
expect unfolded 1 "pulsarlo los despliega"
expect notices 3 "sin abrir ni quitar ninguno"
shoot 2g-grupo-desplegado
move "${DESKTOP[@]}"
expect panels none "el centro se cierra al irse el puntero"
expect unfolded 0 "y sus grupos vuelven a plegarse"
click "${CONTROL_CENTER[@]}"
expect panels control-center "«No molestar» está en el panel de control"
click "${QUIET[@]}"
expect quiet yes "un clic en él pide silencio"
shoot 2g-no-molestar
click "${DESKTOP[@]}"
expect panels none "y pulsar fuera cierra el panel"
notify -a Mensajes "Ana" "¿Sigues ahí?"
expect notices 4 "sin molestar, los avisos se guardan"
still 0.6 banners 0 "sin asomar"
notify -u critical -a Energía "Batería baja" "Queda un 10 %: conecta el cargador."
expect banners 1 "lo urgente asoma igual"
shoot 2h-aviso-urgente
still 6 banners 1 "y no se va solo"
"$BIN" toggle notifications
expect panels notifications "la orden «toggle notifications» abre el centro"
expect hold pinned "y lo deja fijo"
expect banners 0 "con lo urgente ya dentro"
click "${CENTER_CLEAR[@]}"
expect notices 0 "«Borrar todo» vacía el centro"
shoot 2i-centro-vacio
click "${DESKTOP[@]}"
expect panels none "y pulsar fuera lo cierra"
click "${CONTROL_CENTER_QUIET[@]}"
expect panels control-center "el panel de control se abre otra vez"
click "${QUIET[@]}"
expect quiet no "otro clic en «No molestar» deja de pedir silencio"
click "${DESKTOP[@]}"
expect panels none "y el panel se cierra"

# Lo que llega a la ventana de debajo.
start_window
BEFORE=$(clicks)
click "${DESKTOP[@]}"
sleep 0.4
(($(clicks) > BEFORE)) || fail "con todo cerrado, el clic no llegó a la ventana de debajo"
passed "con todo cerrado, los clics llegan a la ventana de debajo"
move "${CONTROL_CENTER[@]}"
expect panels control-center "el panel se abre con el puntero sobre una ventana"
BEFORE=$(keys)
press x
(($(keys) > BEFORE)) || fail "con el panel abierto, la tecla no llegó a la ventana"
passed "el panel no se queda con el teclado: lo que se teclea sigue yendo a la ventana"
BEFORE=$(clicks)
click "${DESKTOP[@]}"
sleep 0.4
(($(clicks) > BEFORE)) || fail "con el panel abierto por el puntero, un clic lejos de él no llegó a la ventana"
passed "y un clic lejos del panel también llega a la ventana"
expect panels none "tras lo cual el panel se cierra, porque el puntero se fue"
click "${CONTROL_CENTER[@]}"
expect hold pinned "un clic en el icono lo deja fijo"
move "${DESKTOP[@]}"
still 0.7 panels control-center "fijo, no se cierra por irse el puntero"
BEFORE=$(clicks)
click "${DESKTOP[@]}"
expect panels none "pulsar fuera lo cierra"
sleep 0.3
(($(clicks) == BEFORE)) || fail "el clic que cierra el panel fijo llegó también a la ventana"
passed "y ese clic se queda en el panel: no llega a la ventana"
click "${LOGO[@]}"
expect panels system-menu "un clic en el logotipo fija el menú del sistema"
click "${BAR_GAP[@]}"
expect panels none "pulsar en la barra, fuera de sus iconos, también cierra"
notify -a Mensajes "Ana" "Ya estoy abajo."
expect banners 1 "un aviso asoma con una ventana debajo"
BEFORE=$(clicks)
click "${DESKTOP[@]}"
sleep 0.4
(($(clicks) > BEFORE)) || fail "con un aviso asomando, un clic lejos de él no llegó a la ventana"
passed "con un aviso asomando, los clics lejos de él siguen llegando a la ventana"
BEFORE=$(clicks)
click "${BANNER[@]}"
expect banners 0 "pulsar el aviso lo quita"
sleep 0.3
(($(clicks) == BEFORE)) || fail "el clic en el aviso llegó también a la ventana"
passed "y ese clic se queda en el aviso: no llega a la ventana"
expect notices 0 "que ya no está guardado"
# El volumen que asoma no atiende al ratón ni al teclado: lo de debajo sigue respondiendo.
"$BIN" volume up
expect hud yes "el volumen asoma con una ventana debajo"
BEFORE=$(clicks)
click "${HUD[@]}"
sleep 0.4
(($(clicks) > BEFORE)) || fail "un clic sobre el volumen que asoma no llegó a la ventana de debajo"
passed "un clic sobre él llega a la ventana: el volumen que asoma no atiende al ratón"
"$BIN" volume down
BEFORE=$(keys)
press x
(($(keys) > BEFORE)) || fail "con el volumen asomando, la tecla no llegó a la ventana"
passed "ni se queda con el teclado"
wait_for 4 is hud no || fail "el volumen que asoma no se fue solo: hud=$(field hud)"
stop_window

# El detalle de cada control: lo que se administra de él.
click "${CONTROL_CENTER[@]}"
expect panels control-center "un clic en su icono abre el panel de control"
expect detail none "con sus controles a la vista"
click "${WIFI_NAME[@]}"
expect detail wifi "pulsar el nombre del Wi-Fi abre su detalle"
expect wifi on "sin apagarlo"
expect rows 2 "con las redes que el sistema conoce"
expect lit 0 "y la que está en uso, encendida"
shoot 3a-detalle-wifi
click "${NET_1[@]}"
expect lit none "pulsar la red en uso sale de ella"
click "${NET_2[@]}"
expect lit 0 "y pulsar otra conocida entra en ella"
click "${DETAIL_SWITCH[@]}"
expect wifi off "el interruptor del detalle apaga el Wi-Fi"
expect rows 0 "y apagado no hay redes que enseñar"
expect detail wifi "sin salir del detalle"
click "${DETAIL_SWITCH[@]}"
expect wifi on "y lo vuelve a encender"
expect rows 2 "con lo que vuelven sus redes"
click "${OTHERS[@]}"
expect rows 5 "«Otras redes» despliega las que el sistema no conoce"
shoot 3b-otras-redes
click "${NET_OPEN[@]}"
expect lit 0 "una red abierta entra con pulsarla"
click "${OTHERS_LOWER[@]}"
expect rows 3 "y ya es una de las conocidas"
click "${OTHERS_LOWER[@]}"
expect rows 5 "las demás se despliegan otra vez"
click "${NET_LOCKED[@]}"
expect panels none "una red nueva con contraseña cierra el panel: la pregunta su diálogo"
move "${DESKTOP[@]}"
"$BIN" toggle control-center
expect panels control-center "la orden «toggle control-center» abre el panel"
expect detail none "con sus controles, no con el último detalle"
"$BIN" toggle control-center
expect panels none "y lo cierra"
move "${BAR_WIFI[@]}"
expect panels control-center "posar el puntero en el icono del Wi-Fi abre el panel"
expect detail wifi "ya con su detalle"
expect hold hover "sostenido por el puntero"
move "${BAR_SOUND[@]}"
expect detail sound "y al pasar al icono del sonido cambia de detalle"
expect lit 0,3 "con la salida y la entrada en uso encendidas"
move "${OUTPUT_2[@]}"
still 0.7 panels control-center "bajar del icono al detalle no lo cierra"
shoot 3c-detalle-sonido
click "${OUTPUT_2[@]}"
expect lit 1,3 "pulsar otra salida la elige"
click "${INPUT_2[@]}"
expect lit 1,4 "y otra entrada, lo mismo"
drag "${DETAIL_VOLUME_45[@]}" "${DETAIL_VOLUME_80[@]}"
VOLUME=$(field volume)
((VOLUME >= 76 && VOLUME <= 84)) || fail "arrastrar el volumen del detalle a 80 lo dejó en $VOLUME"
passed "el deslizador del detalle sube el volumen a $VOLUME"
drag "${DETAIL_VOLUME_80[@]}" "${DETAIL_VOLUME_45[@]}"
VOLUME=$(field volume)
((VOLUME >= 41 && VOLUME <= 49)) || fail "arrastrar el volumen del detalle a 45 lo dejó en $VOLUME"
passed "y lo baja a $VOLUME"
expect detail sound "sin salir del detalle"
click "${DETAIL_BACK[@]}"
expect detail none "la flecha vuelve a los controles"
expect panels control-center "con el panel aún abierto"
click "${BLUETOOTH_NAME[@]}"
expect detail bluetooth "pulsar el nombre del Bluetooth abre el suyo"
expect bluetooth on "sin apagarlo"
expect rows 3 "con los dispositivos emparejados"
expect lit 0 "y el conectado, encendido"
click "${DEVICE_2[@]}"
expect lit 0,1 "pulsar otro dispositivo lo conecta"
shoot 3d-detalle-bluetooth
click "${DETAIL_SWITCH[@]}"
expect bluetooth off "su interruptor apaga el Bluetooth"
expect rows 0 "y apagado no hay dispositivos que enseñar"
click "${DETAIL_SWITCH[@]}"
expect bluetooth on "y lo vuelve a encender"
click "${DETAIL_BACK[@]}"
expect detail none "se vuelve a los controles"
move "${DESKTOP[@]}"
click "${DESKTOP[@]}"
expect panels none "y el panel se cierra al irse"

click "${CONTROL_CENTER[@]}"
expect panels control-center "un clic en su icono abre el panel de control otra vez"
click "${BLUETOOTH[@]}"
expect bluetooth off "un clic apaga el Bluetooth"
click "${PLAY[@]}"
expect playing no "un clic pausa la música"
drag "${VOLUME_45[@]}" "${VOLUME_80[@]}"
VOLUME=$(field volume)
((VOLUME >= 76 && VOLUME <= 84)) || fail "arrastrar el volumen a 80 lo dejó en $VOLUME"
passed "arrastrar el tirador sube el volumen de 45 a $VOLUME"
click "${MUTE[@]}"
expect muted yes "un clic en el altavoz silencia"
click "${DARK_MODE[@]}"
expect mode light "un clic en el botón del modo oscuro pasa a modo claro"
shoot 3-panel-en-claro
click "${CONTROL_CENTER[@]}"
expect panels none "otro clic en su icono lo cierra"
still 0.5 panels none "y no se reabre solo con el puntero aún encima"
"$BIN" toggle control-center
expect hold pinned "la orden «toggle control-center» lo abre fijo"
"$BIN" toggle control-center
expect panels none "y la misma orden lo cierra"

"$BIN" toggle spotlight
expect panels spotlight "la orden «toggle spotlight» abre el buscador"
press pan
expect query pan "lo que se teclea llega al buscador"
expect hits 3 "y salen resultados"
shoot 4-buscador
press -k Down
expect selected 1 "la flecha baja a la segunda fila"
press -k Return
expect panels none "Intro abre lo elegido y cierra el buscador"
"$BIN" toggle spotlight
expect panels spotlight "el buscador se abre otra vez"
expect answer none "vacío, no hay cuenta que hacer"
press '12*7'
expect answer 84 "una cuenta da su resultado según se escribe"
expect hits 2 "en la primera fila, sobre la de buscar en la web"
shoot 4b-calculadora
press -k Return
expect panels none "Intro se lleva el resultado y cierra el buscador"
"$BIN" toggle spotlight
expect panels spotlight "el buscador se abre de nuevo"
"$BIN" volume up
expect hud yes "con el buscador abierto, el volumen asoma igual"
press pa
expect query pa "y el buscador sigue con el teclado"
"$BIN" volume down
shoot 4c-volumen-con-el-buscador
press -k Escape
expect panels none "Esc lo cierra"
click "${SEARCH[@]}"
expect panels spotlight "un clic en la lupa abre el buscador"
click "${DESKTOP[@]}"
expect panels none "un clic fuera lo cierra"

click "${LOGO[@]}"
expect panels system-menu "un clic en el logotipo abre el menú del sistema"
click "${VIBRANCY[@]}"
expect theme vibrancy "se elige el tema Vibrancy"
click "${BAR_BACKGROUND[@]}"
expect bar with-background "y la barra con fondo"
click "${MENU_MONITOR[@]}"
expect monitor no "un clic en «Monitor del sistema» lo quita de la barra"
expect vitals none "que deja de decir sus cifras"
expect charts none "y olvida lo que llevaban sus gráficas"
grep -q 'system_monitor = false' "$SETTINGS" || fail "quitar el monitor no se guardó: $(cat "$SETTINGS" 2>&1)"
passed "y queda guardado en settings.toml"
click "${MENU_MONITOR[@]}"
expect monitor yes "otro clic lo vuelve a poner"
expect vitals CPU:12,RAM:63,GPU:8,SSD:50 "con sus cifras de vuelta"
expect charts cpu:61,memory:61,gpu:61 "y sus gráficas"
shoot 5-menu-del-sistema
click "${LOGO[@]}"
expect panels none "otro clic en el logotipo lo cierra"
if ! grep -q 'theme = "vibrancy"' "$SETTINGS" || ! grep -q 'menu_bar = "with-background"' "$SETTINGS" \
    || ! grep -q 'system_monitor = true' "$SETTINGS"; then
    fail "la elección no se guardó: $(cat "$SETTINGS" 2>&1)"
fi
passed "la elección queda guardada en settings.toml"

# Capturar la pantalla: una zona, una ventana o entera. Cada captura avisa de que quedó
# guardada; el aviso y la imagen se quitan antes de la siguiente.
saved() { find "$SHOTS" -name '*.png' -print -quit 2>/dev/null | grep .; }
# captured MEDIDA QUÉ: hay una captura guardada que mide eso.
captured() {
    local size
    wait_for 5 saved || fail "$2: la captura no se guardó en $SHOTS"
    size=$(file -b "$(saved)")
    [[ "$size" =~ $1 ]] || fail "$2: la captura mide «$size»"
    passed "$2 (${BASH_REMATCH[0]} px)"
    expect banners 1 "y un aviso dice que quedó guardada"
    click "${BANNER_CLOSE[@]}"
    expect banners 0 "que se quita con su aspa"
}
open_capture() {
    click "${CONTROL_CENTER[@]}"
    expect panels control-center "el panel de control se abre"
    click "${CAPTURE[@]}"
    expect detail capture "y el botón de captura enseña qué se puede capturar y grabar"
}
open_capture
expect rows 5 "tres cosas que capturar y dos que grabar"
# Con qué se graba: la calidad, los fotogramas por segundo y de dónde sale el sonido.
expect quality very-high "de fábrica se graba en calidad muy alta"
expect fps 60 "a 60 fotogramas por segundo"
expect audio system "y con el sonido del equipo, sin el micrófono"
click "${QUALITY_ULTRA[@]}"
expect quality ultra "un clic en «Ultra» cambia la calidad"
click "${FPS_30[@]}"
expect fps 30 "otro en «30», los fotogramas por segundo"
click "${RECORD_MICROPHONE[@]}"
expect audio system+mic "el interruptor del micrófono lo añade a la grabación"
click "${RECORD_SYSTEM_AUDIO[@]}"
expect audio mic "y el del sonido del equipo lo quita"
click "${RECORD_SYSTEM_AUDIO[@]}"
expect audio system+mic "hasta que se vuelve a poner"
shoot 5b-captura
if ! grep -q 'quality = "ultra"' "$SETTINGS" || ! grep -q 'fps = 30' "$SETTINGS" \
    || ! grep -q 'microphone = true' "$SETTINGS"; then
    fail "los ajustes de grabación no se guardaron: $(cat "$SETTINGS" 2>&1)"
fi
passed "los ajustes de grabación quedan guardados en settings.toml"
click "${SHOT_REGION[@]}"
expect panels none "elegir «Selección» cierra el panel para dejar ver la pantalla"
wait_for 5 pgrep -x slurp || fail "«Selección» no abrió el selector de zona (slurp)"
sleep 0.5
drag 600 400 900 600
# slurp cuenta también el píxel donde se suelta el botón.
captured '30[01] x 20[01]' "y guarda la zona marcada con el ratón"
if command -v wl-paste >/dev/null && wait_for 3 bash -c 'wl-paste --list-types | grep -q image/png'; then
    passed "que además queda en el portapapeles"
else
    echo "aviso: la captura no apareció en el portapapeles"
fi
rm -f "$SHOTS"/*.png

open_capture
click "${SHOT_WINDOW[@]}"
expect panels none "elegir «Ventana» también cierra el panel"
wait_for 5 pgrep -x slurp || fail "«Ventana» no abrió el selector (slurp)"
sleep 0.5
# Las dos ventanas de la demostración van una al lado de la otra: se pulsa la de la izquierda.
click 400 500
captured '942 x 1022' "y un clic en una ventana guarda justo esa ventana"
rm -f "$SHOTS"/*.png

open_capture
click "${SHOT_SCREEN[@]}"
expect panels none "elegir «Pantalla» cierra el panel"
wait_for 5 saved || fail "«Pantalla» no guardó nada en $SHOTS"
sleep 0.3
cp "$(saved)" "$SCRATCH/entera.png"
captured '1920 x 1080' "y guarda la pantalla entera"
rm -f "$SHOTS"/*.png
# La captura espera a que el panel se haya quitado: tiene que ser igual que la pantalla ahora,
# sin nada abierto.
sleep 0.8
grim -o HEADLESS-1 "$SCRATCH/sin-panel.png"
if command -v magick >/dev/null; then
    DIFFERENT=$(magick compare -metric AE "$SCRATCH/entera.png" "$SCRATCH/sin-panel.png" null: 2>&1 || true)
    [[ "${DIFFERENT%% *}" == 0 ]] \
        || fail "en la captura de la pantalla entera sale algo que ya no está: $DIFFERENT píxeles distintos"
    passed "en la que no sale el panel: es igual que la pantalla sin nada abierto"
else
    echo "aviso: sin magick no se compara la captura con la pantalla"
fi

# Grabar la pantalla. Aquí el grabador es de mentira: el de verdad no mira esta pantalla.
expect recording no "al arrancar no se graba nada"
open_capture
click "${RECORD_SCREEN[@]}"
expect panels none "elegir grabar la pantalla cierra el panel"
expect recording yes "y empieza a grabar en cuanto se ha quitado"
TIMER=$(field timer)
[[ "$TIMER" =~ ^0:0[0-9]$ ]] || fail "la barra no dice cuánto lleva la grabación (timer=$TIMER)"
passed "y la barra dice cuánto lleva: $TIMER"
shoot 5c-grabando
sleep 1.6
LATER=$(field timer)
[[ "$LATER" =~ ^0:0[0-9]$ && "$LATER" > "$TIMER" ]] || fail "el tiempo de la grabación no avanza: de $TIMER a $LATER"
passed "que avanza con los segundos: $LATER"
click "${CONTROL_CENTER[@]}"
click "${CAPTURE[@]}"
expect detail capture "mientras se graba, el detalle de captura"
expect rows 4 "ofrece parar en vez de grabar"
expect lit 3 "con su botón encendido"
click "${QUALITY_MEDIA[@]}"
still 0.4 quality ultra "y no deja cambiar los ajustes a media grabación"
click "${DESKTOP[@]}"
expect panels none "se cierra el panel"
expect recording yes "sin dejar de grabar"
SPOT=$(field spot)
click "$((SPOT - BAR_RECORDING_BEFORE_SPOT))" 20
expect recording no "y un clic en el botón que sale en la barra para la grabación"
expect timer none "con lo que la barra deja de contar"

# La voz: el dictado y las reuniones de Hex. Aquí Hex es de mentira: el de verdad escucharía el
# micrófono y pegaría lo dictado en la ventana que tiene el teclado.
expect hex running "el Hex de la demostración está en marcha"
expect dictation idle "sin dictar nada"
expect meeting idle "y sin grabar ninguna reunión"
start_window
click "${CONTROL_CENTER[@]}"
expect panels control-center "el panel de control se abre"
BEFORE=$(clicks)
click "${DICTATION[@]}"
expect dictation listening "un clic en «Dictado» empieza a dictar"
(($(clicks) == BEFORE)) || fail "el clic en «Dictado» llegó también a la ventana"
passed "y ese clic se queda en el panel: no llega a la ventana"
BEFORE=$(keys)
press x
(($(keys) > BEFORE)) || fail "mientras se dicta, la tecla no llegó a la ventana"
passed "el panel no se queda con el teclado: lo que Hex pegue va a la ventana"
click "${MEETING[@]}"
expect meeting recording "un clic en «Reunión» empieza a grabarla"
expect dictation listening "sin parar el dictado"
shoot 5d-voz
click "${DESKTOP[@]}"
expect panels none "pulsar fuera cierra el panel"
expect dictation listening "y se sigue dictando"
expect meeting recording "y grabando la reunión"
# Con la pantalla grabándose a la vez, en la barra hay dos botones: el rojo es el de la pantalla
# y el micrófono naranja, a su izquierda, el del dictado. La reunión no lleva ninguno.
open_capture
click "${RECORD_SCREEN[@]}"
expect panels none "elegir grabar la pantalla cierra el panel"
expect recording yes "y la graba"
expect dictation listening "sin dejar de dictar"
expect meeting recording "ni de grabar la reunión"
shoot 5e-voz-en-la-barra
SPOT=$(field spot)
click "$((SPOT - BAR_DICTATION_BESIDE_RECORDING))" 20
expect dictation idle "un clic en el micrófono de la barra para el dictado"
expect recording yes "y no la grabación de la pantalla"
expect meeting recording "ni la reunión"
click "$((SPOT - BAR_RECORDING_BEFORE_SPOT))" 20
expect recording no "el botón rojo de la barra para la grabación de la pantalla"
expect meeting recording "y la reunión sigue"
# Donde saldría un botón de la reunión no hay nada que pulsar.
click "$((SPOT - BAR_DICTATION_BEFORE_SPOT))" 20
still 0.6 meeting recording "la reunión no tiene botón en la barra: un clic ahí no la para"
# Se para donde se empezó: con el panel abierto, otro clic en su píldora.
click "${CONTROL_CENTER[@]}"
expect panels control-center "el panel de control se abre otra vez"
click "${MEETING[@]}"
expect meeting idle "otro clic en «Reunión» la para"
click "${DICTATION[@]}"
expect dictation listening "un clic en «Dictado» dicta"
click "${DICTATION[@]}"
expect dictation idle "y otro en la misma píldora lo para"
click "${DICTATION[@]}"
expect dictation listening "se dicta otra vez"
click "${DESKTOP[@]}"
expect panels none "y pulsar fuera cierra el panel"
# Sin nada más en marcha, el micrófono va junto a las cifras del monitor.
click "$((SPOT - BAR_DICTATION_BEFORE_SPOT))" 20
expect dictation idle "solo en la barra, un clic en el micrófono también lo para"
stop_window

ALREADY=$("${BAR[@]}" 2>&1)
[[ "$ALREADY" == *"ya está en marcha"* ]] || fail "una segunda barra no vio a la primera: $ALREADY"
passed "una segunda barra no arranca: «$ALREADY»"

click "${LOGO[@]}"
expect panels system-menu "el menú del sistema se abre otra vez"
click "${MENU_QUIT[@]}"
wait_for 5 bash -c "! kill -0 $BAR_PID" || fail "la barra no salió con «Salir» del menú"
BAR_PID=
passed "«Salir de Linux Control Panel», en el menú, cierra la barra"
REST=$(swaymsg -t get_workspaces -r | jq -c '.[0].rect')
[[ "$REST" == '{"x":0,"y":0,"width":1920,"height":1080}' ]] || fail "al salir no devolvió su franja: $REST"
passed "al salir devuelve su franja"

start_bar
expect theme vibrancy "al volver a arrancar recuerda el tema"
expect bar with-background "y la barra con fondo"
shoot 6-reabierta

# Desenchufar el monitor y volver a enchufarlo no deja el escritorio sin barra: al irse la
# pantalla el compositor le cierra las capas, y al volver la barra las pone otra vez.
reserved() { [[ "$(swaymsg -t get_workspaces -r | jq -c '.[0].rect')" == "$STRIP" ]]; }
swaymsg output HEADLESS-1 disable >/dev/null
sleep 1
gone "$BAR_PID" && fail "la barra se cerró al irse su pantalla"
passed "sin pantalla la barra sigue en marcha"
swaymsg output HEADLESS-1 enable >/dev/null
wait_for 10 reserved \
    || fail "volvió la pantalla y la barra no: a las ventanas les queda $(swaymsg -t get_workspaces -r | jq -c '.[0].rect')"
passed "y al volver la pantalla reserva otra vez su franja"
expect panels none "y contesta como antes"
shoot 6b-pantalla-de-vuelta

# «quit» y lanzarla otra vez sin esperar, como propone scripts/install.sh: la nueva no se rinde
# por encontrar el mando de la vieja, que aún se está yendo.
OLD=$BAR_PID
"$BIN" quit
start_bar
gone "$OLD" || fail "tras «quit», la barra de antes sigue en marcha"
gone "$BAR_PID" && fail "la barra lanzada justo después de «quit» no se quedó"
passed "«quit» y lanzarla otra vez sin esperar deja una barra: la nueva"
expect panels none "que contesta"
"$BIN" quit
wait_for 5 bash -c "! kill -0 $BAR_PID" || fail "la barra no salió con «quit»"
BAR_PID=
passed "la orden «quit» cierra la barra"

echo "--- $CHECKS comprobaciones pasadas; capturas en $OUT"
if [[ -s "$SCRATCH/bar.log" ]]; then
    echo "--- avisos de la barra"
    cat "$SCRATCH/bar.log"
fi
