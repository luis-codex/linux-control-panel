#!/usr/bin/env bash
# Instala linux-control-panel para tu usuario, donde cargo instala los suyos (~/.cargo/bin).
# No usa sudo ni toca la configuración de Hyprland: que arranque con la sesión se añade a mano
# (ver README).
#
# Uso: scripts/install.sh            instala o actualiza
#      scripts/install.sh --remove   cierra la barra y la quita (los ajustes guardados se quedan)
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
BIN="${CARGO_INSTALL_ROOT:-${CARGO_HOME:-$HOME/.cargo}}/bin/linux-control-panel"

case "${1:-}" in
    "") ;;
    --remove)
        # Si no hay barra en marcha no hay nada que cerrar.
        if [[ -x "$BIN" ]]; then "$BIN" quit 2>/dev/null || true; fi
        cargo uninstall linux-control-panel
        echo "quitada; tus ajustes siguen en ${XDG_CONFIG_HOME:-$HOME/.config}/linux-control-panel/settings.toml"
        exit 0
        ;;
    *)
        echo "uso: scripts/install.sh [--remove]" >&2
        exit 2
        ;;
esac

# Cada control habla con el sistema por una de estas herramientas. Sin la suya, ese control sale
# como «No disponible»; el resto funciona.
for tool in wpctl pactl nmcli nmtui-connect bluetoothctl busctl gdbus playerctl gsettings grim slurp wl-copy hyprctl hex setsid; do
    command -v "$tool" >/dev/null || echo "aviso: falta $tool"
done

# Perfil dev, que ya va optimizado (ver Cargo.toml): es el mismo binario que usan las pruebas, y
# así no hay que compilar GPUI dos veces.
CARGO_TARGET_DIR="$ROOT/target" cargo install --path "$ROOT" --locked --debug

echo "binario: $BIN"
if "$BIN" state >/dev/null 2>&1; then
    echo "la barra en marcha sigue con el binario anterior; para cambiarla:"
    echo "  linux-control-panel quit && setsid -f linux-control-panel"
else
    echo "para ponerla ahora:"
    echo "  setsid -f linux-control-panel"
fi
