<p align="center">
  <img src="docs/images/hero.webp" alt="Linux Control Panel: una barra de menús y un centro de control de cristal sobre un escritorio" width="100%">
</p>

<p align="center">
  <a href="https://github.com/luis-codex/linux-control-panel/actions/workflows/ci.yml"><img src="https://github.com/luis-codex/linux-control-panel/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-6c5ce7" alt="Licencia MIT"></a>
  <img src="https://img.shields.io/badge/Rust-2024-e06c4f" alt="Rust, edición 2024">
  <img src="https://img.shields.io/badge/Wayland-Hyprland-2bb3a3" alt="Wayland, Hyprland">
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Español</b>
</p>

Linux Control Panel le da a Hyprland las piezas de escritorio que echa de menos quien viene de
macOS: barra de menús, centro de control, buscador, centro de notificaciones y monitor del equipo.
Corren en un solo proceso de Rust, comparten un diseño y no piden root.

Cada control lee el estado real de tu equipo y lo cambia. El cristal se calcula con los píxeles que
hay detrás de cada panel: desenfoque, refracción en el canto y un tinte que sube hasta que el texto
llega a un contraste de 4,5:1.

<p align="center">
  <img src="docs/images/demo.webp" alt="Al pasar el puntero por la barra se abren el centro de control, las notificaciones, el monitor y los espacios; luego el buscador encuentra una aplicación y resuelve 200 + 10%" width="100%">
</p>

## Qué trae

<table>
  <tr>
    <td width="50%"><img src="docs/images/control-center.webp" alt="Centro de control"></td>
    <td width="50%"><img src="docs/images/notifications.webp" alt="Centro de notificaciones"></td>
  </tr>
  <tr>
    <td><b>Centro de control.</b> Wi-Fi, Bluetooth, lo que suena, «No molestar», modo oscuro, dictado y volumen. Las redes, los dispositivos y las salidas de audio están a un clic más.</td>
    <td><b>Notificaciones.</b> La barra es el servicio <code>org.freedesktop.Notifications</code>. Los avisos van juntos por aplicación, con sus acciones, sobre un calendario.</td>
  </tr>
  <tr>
    <td><img src="docs/images/monitor.webp" alt="Monitor del equipo"></td>
    <td><img src="docs/images/launcher.webp" alt="Buscador"></td>
  </tr>
  <tr>
    <td><b>Monitor del equipo.</b> Procesador, memoria, gráfica y disco en la barra, y los dos últimos minutos al posar el puntero.</td>
    <td><b>Buscador.</b> Aplicaciones, búsqueda en la web y una calculadora que entiende <code>200 + 10%</code>, <code>sqrt(144)</code> y <code>3,5*2,1</code>.</td>
  </tr>
  <tr>
    <td><img src="docs/images/workspaces.webp" alt="Vista de espacios"></td>
    <td><img src="docs/images/capture.webp" alt="Captura y grabación"></td>
  </tr>
  <tr>
    <td><b>Espacios de trabajo.</b> Cada ventana en miniatura, también las de los espacios que no se ven.</td>
    <td><b>Captura.</b> La pantalla, una zona o una ventana, y grabación con la calidad, los fotogramas y el sonido que elijas.</td>
  </tr>
</table>

Los paneles se abren al posar el puntero en su icono y se cierran al irse. Un clic los deja fijos.

### Dos materiales, en claro y en oscuro

**Liquid Glass** (arriba) dobla lo que tiene detrás. **Vibrancy** (abajo) es esmerilado y mate. La
disposición es la misma en los dos, y el modo claro u oscuro sigue al de tu escritorio.

<p align="center">
  <img src="docs/images/themes.webp" alt="El centro de control en Liquid Glass y en Vibrancy, cada uno en oscuro y en claro" width="100%">
</p>

## Instalar

Hacen falta Hyprland y [Rust](https://rustup.rs). En Arch Linux:

```sh
sudo pacman -S --needed base-devel git wayland libxkbcommon fontconfig vulkan-icd-loader inter-font

git clone https://github.com/luis-codex/linux-control-panel
cd linux-control-panel
scripts/install.sh
setsid -f linux-control-panel
```

El script deja el binario en `~/.cargo/bin`. No usa sudo ni toca la configuración del compositor.
`scripts/install.sh --remove` lo deshace.

**¿Solo quieres verlo?** `cargo run -- demo` abre una ventana con todas las piezas y datos de
ejemplo. No cambia nada en tu sistema.

Cada control usa una herramienta del sistema. Si falta, ese control sale como «No disponible» y el
resto funciona. La lista, el arranque con la sesión, las teclas del volumen y todas las órdenes
están en la [guía](docs/guia.md).

## Arquitectura

<p align="center">
  <img src="docs/images/architecture.es.webp" alt="La interfaz en GPUI a la izquierda, el dominio y sus 19 puertos en el centro y, a la derecha, los adaptadores de Hyprland, PipeWire, NetworkManager, BlueZ, D-Bus, las capturas y el núcleo" width="100%">
</p>

| Capa | Qué hay |
| --- | --- |
| [`src/domain`](src/domain) | Cristal, disposición, movimiento, búsqueda, calculadora y 19 puertos. No importa GPUI ni los adaptadores, y no hace entrada y salida |
| [`src/infra`](src/infra) | Un adaptador por servicio: herramientas de línea de órdenes, D-Bus, Wayland, `/proc` y `/sys` |
| [`src/ui`](src/ui) | La barra, los paneles y el buscador, pintados con [GPUI](https://www.gpui.rs), el framework de Zed |

Tres decisiones que conviene saber antes de leer el código:

- **La aplicación pinta su propio cristal.** Hyprland desenfoca, pero con un ajuste global y sin
  refracción. Aquí cada panel captura la pantalla al abrirse y fabrica su pieza en la CPU, en
  varios hilos. Así dos temas pueden ser dos materiales distintos y el contraste se puede
  garantizar.
- **Cada puerto tiene un doble en memoria.** La demostración, las pruebas y las capturas de esta
  página corren sobre ellos, sin tocar la red, los altavoces ni los datos de nadie.
- **El movimiento se puede interrumpir.** Los paneles van con muelles sin rebote. Uno que se está
  cerrando da la vuelta desde donde iba. Si el escritorio pide menos movimiento, solo se funden.

El [diagrama completo](docs/images/architecture-full.webp) enseña cada componente y cada llamada. Su
original, [`docs/architecture.drawio`](docs/architecture.drawio), se abre con draw.io.

## Pruebas

```sh
cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test
```

- **621 pruebas** de las reglas, los adaptadores y la interfaz, que se pinta sin pantalla.
- **285 comprobaciones de uso** con la barra de verdad en un Sway sin pantalla, con ratón y teclado
  virtuales. Posan el puntero, pulsan, arrastran, teclean, desenchufan el monitor y miden que el
  movimiento va al ritmo de la pantalla: `scripts/shoot-sway.sh CARPETA`.

## Límites

- Está hecho y probado en Arch Linux con Hyprland. Los espacios y la ventana activa lo necesitan.
- Un solo monitor. Si se desenchufa, la barra espera y vuelve con la pantalla.
- La interfaz está en español y todavía no se puede traducir.
- Lo que se ve a través del cristal queda quieto mientras el panel está abierto.
- Bluetooth conecta lo ya emparejado. No empareja dispositivos nuevos.
- El monitor lee gráficas NVIDIA y AMD, no Intel.

La lista completa está en la [guía](docs/guia.md#límites-conocidos).

## Colaborar

Los issues y los pull requests son bienvenidos. [CONTRIBUTING.md](CONTRIBUTING.md) explica las
capas, las comprobaciones y cómo añadir un control. Las traducciones y el segundo monitor son
buenos sitios para empezar.

## Licencia

[MIT](LICENSE) © [Luis Tenorio](https://ltenorio.com)

Los iconos de trazo son de [Lucide](https://lucide.dev), con [licencia ISC](assets/icons/LICENSE-LUCIDE).
Los fondos de [`assets/wallpapers`](assets/wallpapers) se generaron para este proyecto. El proyecto
no tiene relación con Apple y no incluye fuentes, iconos ni código suyos.
