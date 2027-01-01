//! Un ratón virtual para el banco de pruebas (`scripts/shoot-sway.sh`): se mueve, pulsa o
//! arrastra en la pantalla del compositor al que apunta `WAYLAND_DISPLAY`, con el protocolo
//! `wlr-virtual-pointer`. No forma parte del programa.
//!
//! Uso: pointer ANCHOxALTO move X Y
//!      pointer ANCHOxALTO click X Y
//!      pointer ANCHOxALTO drag X1 Y1 X2 Y2
//!      pointer ANCHOxALTO serve
//!
//! `serve` lee esas mismas órdenes de la entrada, una por línea, y contesta `ok` a cada una
//! cuando ya la hizo. El ratón sigue enchufado entre una y otra, como uno de verdad: así el
//! puntero se queda donde se dejó.

use std::io::{BufRead as _, Write as _};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_pointer::ButtonState;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;

const USAGE: &str = "uso: pointer ANCHOxALTO (move X Y | click X Y | drag X1 Y1 X2 Y2 | serve)";
/// Botón izquierdo, como lo numera el núcleo (`BTN_LEFT`).
const LEFT_BUTTON: u32 = 0x110;
/// Lo que tardan las aplicaciones en enterarse de que ha aparecido un ratón.
const SETTLE: Duration = Duration::from_millis(350);
const STEP: Duration = Duration::from_millis(40);
/// Pasos de un arrastre entre sus dos puntos.
const DRAG_STEPS: u32 = 8;

struct Client;

impl Dispatch<WlRegistry, GlobalListContents> for Client {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Client: ZwlrVirtualPointerManagerV1);
delegate_noop!(Client: ZwlrVirtualPointerV1);

struct Pointer {
    device: ZwlrVirtualPointerV1,
    queue: EventQueue<Client>,
    extent: (u32, u32),
    started: Instant,
}

impl Pointer {
    fn connect(extent: (u32, u32)) -> Result<Self> {
        let connection = Connection::connect_to_env().context("no hay compositor de Wayland")?;
        let (globals, queue) = registry_queue_init::<Client>(&connection)?;
        let handle = queue.handle();
        let manager: ZwlrVirtualPointerManagerV1 = globals
            .bind(&handle, 1..=2, ())
            .context("el compositor no ofrece wlr-virtual-pointer")?;
        let device = manager.create_virtual_pointer(None, &handle, ());
        let mut pointer = Self {
            device,
            queue,
            extent,
            started: Instant::now(),
        };
        pointer.flush(SETTLE)?;
        Ok(pointer)
    }

    fn time(&self) -> u32 {
        self.started.elapsed().as_millis() as u32
    }

    /// Entrega lo enviado al compositor y espera a que las aplicaciones lo vean.
    fn flush(&mut self, wait: Duration) -> Result<()> {
        self.queue.roundtrip(&mut Client)?;
        sleep(wait);
        Ok(())
    }

    fn go(&mut self, (x, y): (u32, u32)) -> Result<()> {
        self.device
            .motion_absolute(self.time(), x, y, self.extent.0, self.extent.1);
        self.device.frame();
        self.flush(STEP)
    }

    fn button(&mut self, state: ButtonState) -> Result<()> {
        self.device.button(self.time(), LEFT_BUTTON, state);
        self.device.frame();
        self.flush(STEP)
    }

    /// Hace una orden: `move X Y`, `click X Y` o `drag X1 Y1 X2 Y2`.
    fn run(&mut self, order: &[&str]) -> Result<()> {
        let numbers: Vec<u32> = order
            .iter()
            .skip(1)
            .map(|word| {
                word.parse()
                    .with_context(|| format!("«{word}» no es un número\n{USAGE}"))
            })
            .collect::<Result<_>>()?;
        match (order.first().copied(), numbers.as_slice()) {
            (Some("move"), &[x, y]) => self.go((x, y)),
            (Some("click"), &[x, y]) => {
                self.go((x, y))?;
                self.button(ButtonState::Pressed)?;
                self.button(ButtonState::Released)
            }
            (Some("drag"), &[x1, y1, x2, y2]) => {
                self.go((x1, y1))?;
                self.button(ButtonState::Pressed)?;
                for step in 1..=DRAG_STEPS {
                    let between = |from: u32, to: u32| {
                        let (from, to) = (i64::from(from), i64::from(to));
                        (from + (to - from) * i64::from(step) / i64::from(DRAG_STEPS)) as u32
                    };
                    self.go((between(x1, x2), between(y1, y2)))?;
                }
                self.button(ButtonState::Released)
            }
            _ => bail!(USAGE),
        }
    }
}

fn main() -> Result<()> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let extent = words
        .first()
        .and_then(|size| size.split_once('x'))
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .context(USAGE)?;
    let order: Vec<&str> = words.iter().skip(1).map(String::as_str).collect();
    if order != ["serve"] {
        let mut pointer = Pointer::connect(extent)?;
        pointer.run(&order)?;
        return pointer.flush(SETTLE);
    }
    let mut pointer = Pointer::connect(extent)?;
    let mut answers = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.context("no se pudo leer la orden")?;
        let order: Vec<&str> = line.split_whitespace().collect();
        if order.is_empty() {
            continue;
        }
        pointer.run(&order)?;
        writeln!(answers, "ok")?;
        answers.flush()?;
    }
    Ok(())
}
