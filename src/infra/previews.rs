//! Las imágenes de las ventanas, pedidas al compositor por Wayland (`ext-image-copy-capture`).
//! Las entrega también de las ventanas de los espacios que no están en pantalla: las pinta
//! aparte para la copia.
//!
//! Abre su propia conexión cada vez y espera al compositor: se llama fuera del hilo de la
//! interfaz. Las ventanas van de una en una y cada espera tiene un plazo, así que una ventana
//! que no contesta no retiene a las demás.

use std::fs::File;
use std::os::fd::AsFd as _;
use std::time::{Duration, Instant};

use image::RgbaImage;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
use rustix::io::Errno;
use wayland_client::backend::WaylandError;
use wayland_client::protocol::wl_shm;
use wayland_client::{Connection, EventQueue};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::Options;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1;

use crate::domain::previews::{self, PreviewsPort, Wanted};
use crate::domain::shared::service::ServiceError;

mod dispatch;
mod shrink;

use dispatch::Desk;

/// Lo que se espera al compositor en cada paso.
const PATIENCE: Duration = Duration::from_millis(500);
/// Lo que puede durar una tanda entera: pasado esto, las ventanas que falten se quedan con la
/// imagen que tuvieran.
const BUDGET: Duration = Duration::from_secs(2);
/// Lo mayor que se copia de una ventana: 8K en cuatro bytes por px. Cabe en un `i32`, que es
/// como Wayland mide un búfer.
const MAX_BYTES: u64 = 7680 * 4320 * 4;
/// Con qué nombre sale la petición en los errores.
const COMMAND: &str = "wayland: ext-image-copy-capture";

/// Por qué no hay imagen.
#[derive(Debug, thiserror::Error)]
enum Trouble {
    #[error("no hay conexión con el compositor: {0}")]
    Connect(#[from] wayland_client::ConnectError),
    #[error("el compositor no ofrece {0}")]
    Unsupported(&'static str),
    #[error("el compositor no contesta")]
    Silent,
    #[error("el compositor no anuncia esa ventana")]
    Unlisted,
    #[error("la ventana se cerró")]
    Gone,
    #[error("la copia falló: {0}")]
    Copy(String),
    #[error("una ventana de {0} × {1} px no se puede copiar")]
    Size(u32, u32),
    #[error("el compositor no ofrece píxeles de 8 bits por color")]
    Format,
    #[error(transparent)]
    Wayland(#[from] WaylandError),
    #[error(transparent)]
    Dispatch(#[from] wayland_client::DispatchError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<Trouble> for ServiceError {
    fn from(trouble: Trouble) -> Self {
        ServiceError::Failed {
            command: COMMAND.to_string(),
            detail: trouble.to_string(),
        }
    }
}

/// Las ventanas del compositor al que apunta `WAYLAND_DISPLAY`.
#[derive(Default)]
pub struct WaylandPreviews;

impl PreviewsPort for WaylandPreviews {
    fn capture(&self, wanted: &[Wanted]) -> Result<Vec<(String, RgbaImage)>, ServiceError> {
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let mut camera = Camera::connect()?;
        let deadline = Instant::now() + BUDGET;
        let mut shots = Vec::with_capacity(wanted.len());
        let mut first = None;
        for want in wanted {
            if Instant::now() >= deadline {
                first.get_or_insert(Trouble::Silent);
                break;
            }
            match camera.window(&want.id, want.fit) {
                Ok(image) => shots.push((want.id.clone(), image)),
                Err(trouble) => {
                    first.get_or_insert(trouble);
                }
            }
        }
        // Que falte alguna es normal: se cerró entre medias. Que falten todas es que no se puede.
        match first {
            Some(trouble) if shots.is_empty() => Err(trouble.into()),
            _ => Ok(shots),
        }
    }
}

/// Los nombres de las ventanas que anuncia el compositor: con ellos se casa cada ventana con la
/// que el escritorio dice tener.
pub fn listed() -> Result<Vec<String>, ServiceError> {
    Ok(Camera::connect()?
        .desk
        .windows
        .into_iter()
        .map(|(name, _)| name)
        .collect())
}

/// Una conexión con el compositor para copiar ventanas.
struct Camera {
    queue: EventQueue<Desk>,
    desk: Desk,
    connection: Connection,
}

impl Camera {
    fn connect() -> Result<Self, Trouble> {
        let connection = Connection::connect_to_env()?;
        let queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        let mut camera = Self {
            queue,
            desk: Desk::default(),
            connection,
        };
        // Primero llegan los objetos globales; después, las ventanas que anuncia uno de ellos.
        camera.sync()?;
        if !camera.desk.lists {
            return Err(Trouble::Unsupported("ext_foreign_toplevel_list_v1"));
        }
        camera.sync()?;
        Ok(camera)
    }

    /// La ventana `id`, reducida a caber en `fit`.
    fn window(&mut self, id: &str, fit: (u32, u32)) -> Result<RgbaImage, Trouble> {
        let handle = &self.queue.handle();
        let listed = self.desk.windows.iter().find(|(name, _)| name == id);
        let (_, window) = listed.ok_or(Trouble::Unlisted)?;
        let sources = self.desk.sources.clone().ok_or(Trouble::Unsupported(
            "ext_foreign_toplevel_image_capture_source_manager_v1",
        ))?;
        let copies = self
            .desk
            .copies
            .clone()
            .ok_or(Trouble::Unsupported("ext_image_copy_capture_manager_v1"))?;
        let source = sources.create_source(window, handle, ());
        self.desk.begin();
        let session = copies.create_session(&source, Options::empty(), handle, ());
        let image = self.copy(&session, fit);
        session.destroy();
        source.destroy();
        image
    }

    fn copy(
        &mut self,
        session: &ExtImageCopyCaptureSessionV1,
        fit: (u32, u32),
    ) -> Result<RgbaImage, Trouble> {
        let handle = &self.queue.handle();
        // El compositor dice primero de qué tamaño y con qué píxeles quiere el búfer.
        self.wait(|desk| desk.offer.done || desk.copied.is_some())?;
        if let Some(Err(trouble)) = self.desk.copied.take() {
            return Err(trouble);
        }
        let (width, height) = self.desk.offer.size.ok_or(Trouble::Size(0, 0))?;
        let opaque = self.desk.offer.opaque.ok_or(Trouble::Format)?;
        let shm = self
            .desk
            .shm
            .clone()
            .ok_or(Trouble::Unsupported("wl_shm"))?;
        let bytes = u64::from(width) * u64::from(height) * 4;
        if bytes == 0 || bytes > MAX_BYTES {
            return Err(Trouble::Size(width, height));
        }
        let memory = memfd_create("linux-control-panel", MemfdFlags::CLOEXEC)
            .and_then(|memory| ftruncate(&memory, bytes).map(|()| memory))
            .map_err(std::io::Error::from)?;
        // Caben en un `i32`: `MAX_BYTES` no llega a 2^31.
        let (wide, tall) = (width as i32, height as i32);
        let format = if opaque {
            wl_shm::Format::Xrgb8888
        } else {
            wl_shm::Format::Argb8888
        };
        let pool = shm.create_pool(memory.as_fd(), bytes as i32, handle, ());
        let buffer = pool.create_buffer(0, wide, tall, wide * 4, format, handle, ());
        let frame = session.create_frame(handle, ());
        frame.attach_buffer(&buffer);
        frame.damage_buffer(0, 0, wide, tall);
        frame.capture();
        let waited = self.wait(|desk| desk.copied.is_some());
        frame.destroy();
        buffer.destroy();
        pool.destroy();
        waited?;
        self.desk.copied.take().unwrap_or(Err(Trouble::Silent))?;
        let to = previews::fitted((width, height), fit);
        Ok(shrink::shrink(
            &File::from(memory),
            (width, height),
            to,
            opaque,
        )?)
    }

    /// Espera a que el compositor haya atendido todo lo pedido hasta ahora.
    fn sync(&mut self) -> Result<(), Trouble> {
        self.desk.synced = false;
        self.connection.display().sync(&self.queue.handle(), ());
        self.wait(|desk| desk.synced)
    }

    /// Atiende al compositor hasta que se cumple `done`, con un plazo.
    fn wait(&mut self, done: impl Fn(&Desk) -> bool) -> Result<(), Trouble> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.queue.dispatch_pending(&mut self.desk)?;
            if done(&self.desk) {
                return Ok(());
            }
            self.queue.flush()?;
            // Sin guarda es que ya hay eventos leídos por repartir.
            let Some(guard) = self.queue.prepare_read() else {
                continue;
            };
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Trouble::Silent);
            }
            let left = Timespec::try_from(left).map_err(|_| Trouble::Silent)?;
            let ready = {
                let socket = guard.connection_fd();
                poll(&mut [PollFd::new(&socket, PollFlags::IN)], Some(&left))
            };
            match ready {
                // Venció el plazo o una señal cortó la espera: la vuelta siguiente decide.
                Ok(0) | Err(Errno::INTR) => {}
                Ok(_) => match guard.read() {
                    Ok(_) => {}
                    // Otro hilo de esta conexión leyó antes: no queda nada, y no es un fallo.
                    Err(WaylandError::Io(error))
                        if error.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(error) => return Err(error.into()),
                },
                Err(error) => return Err(std::io::Error::from(error).into()),
            }
        }
    }
}
