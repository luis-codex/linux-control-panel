# Guía de Linux Control Panel

Todo lo que hace cada pieza, cómo se ajusta y dónde están sus límites. Para verlo e instalarlo,
empieza por el [README](../README.es.md).

## Qué trae

| Pieza | Qué hace |
| --- | --- |
| **Barra** (arriba, 34 px) | Logotipo de la distribución, aplicación activa, espacios de trabajo, monitor del equipo, iconos de estado y fecha |
| **Menú del sistema** (logotipo) | Tema, fondo de la barra, monitor del equipo, versión, reiniciar, apagar y salir |
| **Monitor del equipo** | Procesador, memoria, gráfica y disco: cuatro cifras en la barra y, al posar el puntero, sus gráficas de los dos últimos minutos |
| **Espacios de trabajo** | El actual resaltado; un clic lleva a otro; un botón abre la vista de todos, con cada ventana en miniatura |
| **Panel de control** | Wi-Fi, Bluetooth, lo que suena, «No molestar», modo oscuro, captura, dictado, reunión y volumen |
| **Detalles** | Wi-Fi: redes; Bluetooth: dispositivos; Sonido: salidas y entradas; Captura: qué capturar, qué grabar y con qué calidad y sonido |
| **Dictado y reunión** | Con Hex: «Dictado» escribe lo que se dice en la ventana activa y «Reunión» graba una reunión y la pasa a texto. Mientras se dicta, un micrófono naranja en la barra lo para |
| **Volumen** | Al cambiarlo con sus teclas, o desde otro programa, asoma un momento abajo, en el centro de la pantalla: por dónde suena y cuánto |
| **Buscador** | Aplicaciones instaladas, búsqueda en la web y calculadora |
| **Notificaciones** | Los avisos de las aplicaciones asoman bajo la barra y se guardan en su centro, que cuelga de la fecha: juntos por aplicación y, debajo, el calendario del mes |

Dos temas, **Liquid Glass** y **Vibrancy**, con modo claro y oscuro. Los dos tienen el mismo
diseño; solo cambia el material. La elección se guarda en
`~/.config/linux-control-panel/settings.toml`.

Los paneles se abren al posar el puntero en su icono de la barra y se cierran al irse. Un clic los
deja fijos; otro clic, o pulsar fuera, los cierra. El buscador pide un clic, porque coge el
teclado.

## Instalar

```sh
scripts/install.sh            # deja el binario en ~/.cargo/bin/linux-control-panel
setsid -f linux-control-panel # pone la barra
```

No usa sudo ni toca la configuración del compositor. `scripts/install.sh --remove` la quita; los
ajustes guardados se quedan.

Cada control habla con el sistema por una herramienta. Si falta, ese control sale como «No
disponible» y el resto funciona:

| Control | Herramientas |
| --- | --- |
| Sonido | `wpctl` (volumen), `pactl` (salidas y entradas) |
| Wi-Fi | `nmcli`; una red nueva con contraseña la pide `nmtui-connect` en una terminal |
| Bluetooth | `bluetoothctl`, `rfkill`, `busctl`, `gdbus` |
| Lo que suena | `playerctl` |
| Modo oscuro | `gsettings` |
| Captura | `grim`, `slurp`, `wl-copy`; `notify-send` para avisar de que quedó guardada |
| Grabación | `gpu-screen-recorder`, `setpriv`; `slurp` para elegir una zona |
| Dictado y reunión | `hex` |
| Espacios y ventana activa | `hyprctl` |
| Miniaturas de las ventanas | ninguna: se las pide al compositor (`ext-image-copy-capture-v1`) |
| Reiniciar y apagar | `systemctl` |
| Notificaciones | ninguna: la barra es el servicio `org.freedesktop.Notifications` |

### Que arranque con la sesión (Hyprland)

No se hace solo. En `hyprland.lua`:

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd("linux-control-panel")
end)

-- El buscador, con el teclado.
hl.bind(mainMod .. " + space", hl.dsp.exec_cmd("linux-control-panel toggle spotlight"))

-- Las piezas ya traen su movimiento: sin la animación de capas del compositor encima.
-- El `.*` hace falta: la regla compara el nombre entero y hay tres superficies.
hl.layer_rule({
    name = "no-anim-linux-control-panel",
    match = { namespace = "^linux-control-panel.*" },
    no_anim = true,
})
```

Si Hyprland no relee el archivo al guardarlo: `hyprctl reload config-only`.

## Órdenes

```text
linux-control-panel                  pone la barra
linux-control-panel toggle PANEL     abre o cierra: control-center, spotlight, system-menu,
                                     workspaces, notifications o monitor
linux-control-panel volume TOQUE     sube, baja o silencia el volumen (up, down o mute) y lo
                                     enseña abajo, en el centro de la pantalla
linux-control-panel quit             cierra la barra
linux-control-panel state            una línea con lo que enseña la barra (para scripts)
linux-control-panel status           lee los servicios del sistema y los enseña; no cambia nada
linux-control-panel demo             una ventana de demostración con datos de mentira
linux-control-panel shot CARPETA     capturas de la demostración, sin abrir nada
```

`linux-control-panel --help` lista las opciones.

## Calculadora

Una cuenta escrita en el buscador da su resultado en la primera fila, según se escribe. Intro, o
un clic, lo deja en el portapapeles (`wl-copy`).

| Se escribe | Da |
| --- | --- |
| `12*7`, `3x4`, `10/4`, `(2+3)*4`, `2(3+4)` | `84`, `12`, `2.5`, `20`, `14` |
| `2^10`, `sqrt(144)`, `√9`, `2 pi` | `1024`, `12`, `3`, `6.283185307` |
| `15% de 80`, `200 + 10%`, `100-20%`, `10 % 3` | `12`, `220`, `80`, `1` (el resto) |
| `3,5*2,1` | `7,35`: con coma si se escribió con coma |

- Un número solo, o una cuenta a medias (`12*`), no da nada; un paréntesis sin cerrar al final
  se da por cerrado.
- `1,234.5` y `1.234,5` son mil doscientos treinta y cuatro y medio. `1,234` a secas no se
  sabe si es mil y pico o uno y pico: no se adivina, y no da resultado.
- Diez cifras como mucho; lo muy grande o muy pequeño, como `1.844674407e19`.

## Notificaciones

La barra atiende `org.freedesktop.Notifications`: mientras está en marcha, los avisos de las
aplicaciones (`notify-send`, el navegador, el correo…) los enseña ella.

- Si otro servicio de notificaciones ya tiene ese nombre, la barra no se lo quita: el centro lo
  dice y el resto funciona.
- Un aviso asoma unos segundos bajo la barra y queda guardado en el centro. Con el puntero encima
  no se va. Los urgentes no se van solos y asoman también con «No molestar».
- «No molestar» está en el panel de control. Con él puesto, una luna lo recuerda junto a la hora.
- En el centro, los avisos de una misma aplicación van juntos: se ve el último y, detrás, asoman
  los demás. Pulsarlo los despliega; «Mostrar menos» los recoge y el aspa quita el grupo entero.
  Al cerrar el centro vuelven a plegarse.
- Pulsar un aviso hace su acción por defecto; sus botones (hasta dos), la suya.
- Sin avisos, el centro lo dice con una línea suelta, sin tarjeta. Debajo va siempre el
  calendario del mes, con el día de hoy marcado.
- No hace: imágenes incrustadas (`image-data`), barras de progreso, sonidos ni guardar los avisos
  entre un arranque y otro.

## El volumen que asoma

Cuando el volumen cambia sin que nadie mueva su deslizador (con las teclas del teclado, con
`wpctl`, desde otro programa), asoma abajo, en el centro de la pantalla, con la cápsula de macOS
Tahoe: por dónde suena, lo lleno que va y una marca por cada toque de cinco puntos. Se queda
segundo y medio tras el último cambio y se va solo.

- No atiende al ratón: lo que tiene debajo sigue respondiendo. Para moverlo con el puntero está
  el panel de control.
- Con su deslizador ya a la vista (el panel de control o el detalle del sonido) no asoma.
- En los cinco segundos que siguen a arrancar la barra, lo que cambie el sistema tampoco: al
  entrar en la sesión el sonido aún se está montando.
- No va pegado al borde de abajo: se separa de él un 14 % del alto de la pantalla (151 px en una
  de 1080). Es `HUD_LIFT`, en `src/domain/layout/hud.rs`.
- Los avisos asoman arriba, bajo la barra: ni lo mueven ni él a ellos.
- Las teclas pueden seguir llamando a `wpctl`: la barra se entera sola. Así, en el tope (0 o
  100 %) no asoma, porque nada cambia, y subirlo estando en silencio no le devuelve la voz. La
  orden `volume` de la barra lo enseña siempre, sin esperar a que el sistema avise, y al subirlo
  le devuelve la voz. Si la barra no está en marcha, falla; por eso lleva `wpctl` detrás:

  ```lua
  local sink = "@DEFAULT_AUDIO_SINK@"
  local held = { locked = true, repeating = true, ignore_mods = true }
  hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd("linux-control-panel volume up || wpctl set-volume -l 1 " .. sink .. " 5%+"), held)
  hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd("linux-control-panel volume down || wpctl set-volume " .. sink .. " 5%-"), held)
  hl.bind("XF86AudioMute", hl.dsp.exec_cmd("linux-control-panel volume mute || wpctl set-mute " .. sink .. " toggle"), { locked = true, ignore_mods = true })
  ```
- `linux-control-panel state` dice en `hud` si está asomando.

## Capturar y grabar

El botón de la cámara, en el panel de control, abre qué capturar y qué grabar.

- **Capturar** la pantalla, una zona marcada con el ratón o una ventana (un clic sobre ella). El
  panel se quita antes, para no salir en la imagen. La captura queda en `Screenshots`, dentro de
  la carpeta de imágenes, y en el portapapeles. Esc, mientras se elige, la cancela.
- **Grabar** la pantalla o una zona, con `gpu-screen-recorder`. Mientras se graba, en la barra
  hay un botón rojo con el tiempo que lleva (`0:07`, `12:34`, `1:02:03`): un clic lo para. El
  vídeo queda en `Screencasts`, dentro de la carpeta de vídeos. Sin `gpu-screen-recorder`
  instalado, el detalle lo dice y capturar sigue funcionando.
- **Ajustes de grabación**, debajo, en el mismo detalle:

  | Ajuste | Se elige | De fábrica |
  | --- | --- | --- |
  | Calidad | Media, Alta, Muy alta o Ultra | Muy alta |
  | FPS | 30, 60 o 120 | 60 |
  | Sonido del equipo | Sí o no | Sí |
  | Micrófono | Sí o no | No |

  Con los dos sonidos van mezclados en una sola pista. Se guardan en `[recording]`, en
  `settings.toml`, donde `fps` admite cualquier valor de 5 a 240. Mientras se graba no se
  pueden cambiar: valen para la grabación siguiente.
- Al acabar, un aviso dice dónde quedó. Si el grabador no puede grabar, o se para solo (por
  ejemplo, al llenarse el disco), otro aviso dice por qué, con sus palabras; lo que escribe queda
  en `$XDG_RUNTIME_DIR/linux-control-panel-grabacion.log`. `linux-control-panel state` dice en
  `recording` si se está grabando, en `timer` cuánto lleva, y en `quality`, `fps` y `audio`
  con qué se graba.
- Si la barra se cierra, o muere, el grabador recibe la misma señal que al pararlo y cierra el
  vídeo.

## Dictado y reunión

Los hace Hex, un programa aparte: la barra le pide las cosas con `hex` y enseña cómo va. Son dos
píldoras del panel de control, encima del sonido.

| Píldora | Un clic | Otro clic |
| --- | --- | --- |
| **Dictado** | Empieza a escuchar | Para, y Hex pega el texto en la ventana que tiene el teclado |
| **Reunión** | Empieza a grabar la reunión | Para, y Hex la pasa a texto |

- Van encendidas mientras hacen algo, y debajo dicen cómo van: «Listo», «Escuchando…»,
  «Grabando», «Transcribiendo» o «No disponible».
- Mientras se dicta, en la barra hay un micrófono naranja: un clic lo para, sin abrir el panel.
  El botón rojo es el de grabar la pantalla. La reunión no sale en la barra: se para donde se
  empezó, con otro clic en su píldora.
- Ni el panel ni la barra cogen el teclado: lo dictado va a la ventana que lo tenía.
- Con Hex instalado y sin arrancar, las píldoras dicen «No disponible» y un clic lo arranca
  (`hex start`; mientras, «Abriendo…»). No dicta ni graba hasta el clic siguiente.
- Sin Hex instalado, o con las reuniones desactivadas en él, la píldora dice «No disponible» y
  no hace nada. Si Hex no hace lo que se le pide, dice «No se pudo». El resto del panel sigue
  igual.
- A Hex se le pregunta cómo está cada 2 segundos (`hex status --json`), en segundo plano, y otra
  vez nada más pedirle algo. Lo que se empiece con sus atajos se ve aquí en 2 segundos como
  mucho.
- Mientras Hex atiende una petición no se le hace otra: empezar o parar una reunión puede
  tardarle 8 segundos, y los clics de mientras tanto no hacen nada. Se le esperan 15 segundos
  para eso y para arrancar; para el dictado, 4.
- `linux-control-panel state` dice en `hex` si está (`missing`, `stopped`, `failed` o
  `running`), y en `dictation` y `meeting` cómo van. `linux-control-panel status` lo dice en la
  línea `voz`.

## Monitor del equipo

En la barra, a la izquierda de los iconos, cuatro cifras en tanto por ciento. Posar el puntero en
ellas abre su pieza, con el detalle; un clic la deja fija.

| Cifra | En la barra | En la pieza | De dónde sale |
| --- | --- | --- | --- |
| **CPU** | Cuánto trabaja el procesador | Su gráfica, cada hilo en su barra, y el modelo, los núcleos e hilos y la temperatura | `/proc/stat`, `/proc/cpuinfo` y su sensor en `/sys/class/hwmon` |
| **RAM** | Memoria en uso | Su gráfica, cuánta de cuánta y el intercambio | `/proc/meminfo` |
| **GPU** | Cuánto trabaja la gráfica | Su gráfica, el modelo, la temperatura y la memoria de vídeo | `nvidia-smi` (NVIDIA) o `/sys/class/drm` (AMD) |
| **SSD** | Lo lleno que va el disco de la carpeta personal | Cada disco: ocupado, total y libre | `df` |

- Cada gráfica cuenta los dos últimos minutos: a la derecha va su escala (100 %, 50 % y 0) y
  debajo su tiempo («hace 2 min», «1 min», «ahora»). Empiezan vacías al arrancar la barra y al
  volver a poner el monitor, y se llenan con una lectura cada 2 segundos. Si algo deja de poder
  leerse, su gráfica empieza de nuevo.
- Las barras del procesador dicen «Por hilo» o, si no tiene hilos de más, «Por núcleo», y cuál
  es el más activo. La temperatura es la del sensor del procesador (`coretemp`, `k10temp`,
  `zenpower` o `cpu_thermal`); sin él, no se dice.
- La memoria en uso es el total menos lo que el núcleo da por disponible (`MemAvailable`): la
  caché de disco no cuenta. El disco va lleno según la cuenta de `df`, lo ocupado frente a lo que
  un usuario puede usar; `df` redondea hacia arriba y puede decir un punto más.
- La cuarta cifra dice **SSD**, **HDD** o **DISCO** según lo que diga `/sys` del dispositivo. En la
  pieza, un disco que pasa del 90 % va en rojo.
- Se mira cada 2 segundos; los discos, cada 30. La barra solo se repinta cuando cambia una cifra;
  con la pieza abierta, también cuando se mueve una gráfica.
- Con una gráfica NVIDIA queda en marcha un `nvidia-smi` que va contando (unos 33 MB de
  memoria). Se para al quitar el monitor y al cerrar la barra.
- Se quita y se pone en el menú del sistema («Monitor del sistema»), o con `system_monitor` en
  `settings.toml`. Quitado, no se mira nada.
- `linux-control-panel state` dice en `monitor` si está puesto, en `vitals` las cuatro cifras y en
  `charts` cuántas lecturas lleva cada gráfica (llenas, 61).

## Desarrollo

```sh
cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test
```

| Carpeta | Qué hay |
| --- | --- |
| `src/domain` | Las reglas, sin GPUI ni entrada y salida: geometría, temas, cristal, muelles, avisos, y los puertos de cada servicio con su doble en memoria |
| `src/infra` | Los adaptadores: cada servicio por su herramienta de línea de órdenes; las notificaciones, por D-Bus (`zbus`) |
| `src/ui` | GPUI: la barra, lo que cuelga de ella y el buscador |
| `src/*.rs` | El binario: órdenes, capturas y la conexión con la barra en marcha |

### Mirar sin pantalla

- `linux-control-panel shot CARPETA` pinta la demostración con el renderizador sin pantalla de
  GPUI: los cuatro aspectos (`todo.png`), cada pieza (`monitor.png`, `volumen.png`, `voz.png`…), y el
  movimiento fotograma a fotograma (`movimiento*.png`), con lo que tarda en pintarse cada uno
  (`movimiento.txt`). Con `--generated` usa un fondo difícil, con zonas muy claras y muy oscuras.
  Se pinta al doble de tamaño y se guarda reducido: un defecto de un solo punto se pierde ahí.
  Lo que haya que mirar punto a punto se mira en las capturas del banco, que van a escala 1.
- `scripts/shoot-sway.sh CARPETA` pone la barra en un sway sin pantalla y la usa con un ratón y un
  teclado virtuales: 285 comprobaciones de lo que pasa al posar el puntero, pulsar, arrastrar,
  teclear, tocar el volumen, dictar, grabar una reunión y desenchufar la pantalla. Va con
  `--demo` y con un bus de D-Bus propio: no toca el sistema ni la sesión. La pantalla de prueba
  va a 60 Hz; con `RATE=100` delante, al refresco que se diga. Capturar se prueba de verdad, con
  `grim` y `slurp` dentro de ese sway; grabar, con un grabador de mentira, porque el de verdad
  graba el monitor real y no esa pantalla; dictar y las reuniones, con un Hex de mentira, porque
  el de verdad escucha el micrófono y escribe en la ventana activa.

- `scripts/screenshots.sh CARPETA` hace las capturas del README en ese mismo sway, a escala 2 y con
  datos de mentira. Con `film` detrás graba el paseo por la barra.

### Cómo está hecho el cristal

Al abrirse un panel, la barra captura lo que hay en pantalla y con eso pinta cada pieza:
desenfoque, tinte, refracción en el canto y reflejo. Por eso los dos temas pueden ser materiales
distintos y el texto se lee siempre (el tinte sube hasta dar 4,5:1 de contraste). Lo que se ve a
través queda quieto mientras el panel está abierto.

### Las miniaturas de las ventanas

La vista de espacios pide al compositor la imagen de cada ventana (`ext-foreign-toplevel-list-v1`
y `ext-image-copy-capture-v1`), también de las que están en un espacio que no se ve. Hyprland da a
cada ventana el mismo nombre en `hyprctl clients` (`stableId`) y en esa lista: así se sabe cuál es
cuál. Las imágenes se encogen por franjas según llegan, a un cuarto del lado de la ventana, y se
sueltan cuando la ventana se cierra. `linux-control-panel status` dice cuántas consigue, en la
línea `miniaturas`.

### El movimiento

Muelles sin rebote, que se pueden interrumpir a medio camino: una pieza que se cierra mientras se
abre da la vuelta desde donde iba. Los valores están en `src/domain/motion.rs`.

| Qué | Cómo |
| --- | --- |
| Un panel que se abre desde la barra | Sube 8 px, en px enteros de la pantalla, y llega en 80 ms, aún a medio fundir; entero a los 120 ms |
| Un panel que se cierra | Por donde vino, en 170 ms |
| Pasar de un panel al de al lado | De golpe, como entre los menús de una barra |
| El volumen que asoma | Como un panel: sube 8 px mientras se hace visible y se va fundiéndose. Lo lleno de su pista va al nuevo valor sin saltar |
| Un control que se abre en su detalle | Menos de 300 ms; el cristal de la pieza que crece se fabrica en cada fotograma, justo de su tamaño |
| El buscador y el cambio de espacio | Sin movimiento: van con el teclado y muchas veces al día |
| Lo que se pulsa | Se atenúa en cuanto baja el botón |

Se pinta al ritmo de la pantalla. GPUI limita a 30 fotogramas por segundo las ventanas que no son
la activa, y estas capas no cogen el teclado: sin quitarles ese tope
(`inactive_frame_interval`), todo se movía a tirones con el puntero quieto en la barra.

`linux-control-panel state` dice en `motion` cómo se pintó el último movimiento: fotogramas, ms
que duró, la peor espera entre dos y lo que más costó preparar uno. En una pantalla de 100 Hz lo
fluido es una espera de 10 ms: `39/392/31/14.1` son 39 fotogramas en 392 ms, uno cada 10 ms. La
peor espera es la del primero, que es el que fabrica el cristal.

Si el escritorio tiene las animaciones quitadas (`gsettings get org.gnome.desktop.interface
enable-animations` dice `false`), las piezas no cambian de sitio: solo se funden.

## Límites conocidos

- Un solo monitor. Si se desenchufa, la barra sigue en marcha y vuelve a ponerse cuando hay
  pantalla. Espacios de trabajo y ventana activa, solo en Hyprland.
- Los menús de la aplicación (Archivo, Edición…) no están: en Hyprland las aplicaciones no los
  publican.
- El buscador encuentra aplicaciones, busca en la web y hace cuentas; archivos, no.
- Los paneles abiertos con el puntero no cogen el teclado: Esc no los cierra.
- Lo de detrás del cristal es una captura: no se mueve mientras el panel está abierto, y los
  paneles se cierran al cambiar de espacio de trabajo.
- Bluetooth no empareja dispositivos nuevos: conecta y desconecta los ya emparejados.
- El volumen que asoma va en la capa de los paneles: bajo una ventana a pantalla completa no se
  ve. Y solo cuenta la salida de audio: el micrófono, no.
- Las miniaturas de la vista de espacios son fotos fijas: se hacen al abrirla y cuando cambian
  las ventanas; no siguen un vídeo. Donde el compositor no las da (probado en Hyprland 0.57) sale
  una placa con el icono de la aplicación.
- Con el perfil de ahorro de energía (`power-profiles-daemon` en `power-saver`), GPUI pinta 30
  fotogramas por segundo y el movimiento se ve a tirones.
- La grabación es de la pantalla o de una zona: de una ventana sola, no. El sonido del equipo y el
  micrófono son los que el sistema tiene por defecto, y van en una sola pista.
- El dictado lo pega Hex en la ventana que tenga el teclado cuando acaba de pasarlo a texto: si
  entre medias se cambia de ventana, va a la nueva. Y lo que dicta o graba por su cuenta (con
  sus atajos) tarda hasta 2 segundos en salir en la barra.
- El monitor no dice nada de las gráficas Intel, ni de los discos sin dispositivo en `/dev` (ZFS).
  De varias gráficas, solo la primera.
- El calendario es el mes en curso: sin citas y sin pasar a otros meses.
- La fecha y el calendario van en inglés, y la hora con 12 horas, como en macOS.
- El cristal es algo más opaco que en Tahoe: Apple acepta menos contraste en el texto.

## De terceros

Los iconos de trazo son de [Lucide](https://lucide.dev) (ISC,
[`assets/icons/LICENSE-LUCIDE`](../assets/icons/LICENSE-LUCIDE)). Los rellenos de la barra son
dibujos propios; los dos de grabar parten de dos de Lucide, con un punto añadido.
