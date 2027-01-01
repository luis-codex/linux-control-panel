//! Lo que el compositor cuenta mientras se copian ventanas: qué ofrece, qué ventanas tiene y
//! cómo va la copia en curso.

use wayland_client::protocol::{wl_buffer, wl_callback, wl_registry, wl_shm, wl_shm_pool};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::{
    self, ExtForeignToplevelHandleV1,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1::{
    self, ExtForeignToplevelListV1,
};
use wayland_protocols::ext::image_capture_source::v1::client::ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1;
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::{
    self, ExtImageCopyCaptureFrameV1,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::{
    self, ExtImageCopyCaptureSessionV1,
};

use super::Trouble;

#[derive(Default)]
pub(super) struct Desk {
    pub shm: Option<wl_shm::WlShm>,
    pub sources: Option<ExtForeignToplevelImageCaptureSourceManagerV1>,
    pub copies: Option<ExtImageCopyCaptureManagerV1>,
    /// El compositor anuncia sus ventanas.
    pub lists: bool,
    /// Las ventanas, cada una con el nombre que le da el compositor.
    pub windows: Vec<(String, ExtForeignToplevelHandleV1)>,
    /// El compositor ya atendió todo lo que se le había pedido.
    pub synced: bool,
    /// La copia en curso: van de una en una.
    pub offer: Offer,
    pub copied: Option<Result<(), Trouble>>,
}

/// Cómo quiere el compositor el búfer de la copia en curso.
#[derive(Default)]
pub(super) struct Offer {
    pub size: Option<(u32, u32)>,
    /// Si los píxeles que ofrece no llevan alfa. `None`: no ofrece ninguno de 8 bits por color.
    pub opaque: Option<bool>,
    /// Ya lo dijo todo.
    pub done: bool,
}

impl Desk {
    /// Empieza otra copia.
    pub fn begin(&mut self) {
        self.offer = Offer::default();
        self.copied = None;
    }
}

delegate_noop!(Desk: ignore wl_shm::WlShm);
delegate_noop!(Desk: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Desk: ignore wl_buffer::WlBuffer);
delegate_noop!(Desk: ignore ExtImageCaptureSourceV1);
delegate_noop!(Desk: ignore ExtForeignToplevelImageCaptureSourceManagerV1);
delegate_noop!(Desk: ignore ExtImageCopyCaptureManagerV1);

impl Dispatch<wl_registry::WlRegistry, ()> for Desk {
    fn event(
        desk: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name, interface, ..
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "wl_shm" => desk.shm = Some(registry.bind(name, 1, handle, ())),
            "ext_foreign_toplevel_list_v1" => {
                // Las ventanas llegan por sus eventos: el objeto en sí no hace falta guardarlo.
                registry.bind::<ExtForeignToplevelListV1, _, _>(name, 1, handle, ());
                desk.lists = true;
            }
            "ext_foreign_toplevel_image_capture_source_manager_v1" => {
                desk.sources = Some(registry.bind(name, 1, handle, ()));
            }
            "ext_image_copy_capture_manager_v1" => {
                desk.copies = Some(registry.bind(name, 1, handle, ()));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for Desk {
    fn event(
        desk: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        desk.synced = true;
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for Desk {
    fn event(
        _: &mut Self,
        _: &ExtForeignToplevelListV1,
        _: ext_foreign_toplevel_list_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(Desk, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for Desk {
    fn event(
        desk: &mut Self,
        window: &ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_foreign_toplevel_handle_v1::Event::Identifier { identifier } => {
                desk.windows.push((identifier, window.clone()));
            }
            ext_foreign_toplevel_handle_v1::Event::Closed => {
                desk.windows.retain(|(_, listed)| listed != window);
            }
            // El título y la aplicación no hacen falta: no salen de aquí.
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureSessionV1, ()> for Desk {
    fn event(
        desk: &mut Self,
        _: &ExtImageCopyCaptureSessionV1,
        event: ext_image_copy_capture_session_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_image_copy_capture_session_v1::Event;
        match event {
            Event::BufferSize { width, height } => desk.offer.size = Some((width, height)),
            // Los dos guardan cada px como B, G, R y un cuarto byte. Si ofrece los dos se pide
            // el que lleva alfa: una ventana translúcida deja ver el fondo, como en pantalla.
            Event::ShmFormat {
                format: WEnum::Value(wl_shm::Format::Argb8888),
            } => desk.offer.opaque = Some(false),
            Event::ShmFormat {
                format: WEnum::Value(wl_shm::Format::Xrgb8888),
            } => {
                desk.offer.opaque.get_or_insert(true);
            }
            Event::Done => desk.offer.done = true,
            Event::Stopped => desk.copied = Some(Err(Trouble::Gone)),
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, ()> for Desk {
    fn event(
        desk: &mut Self,
        _: &ExtImageCopyCaptureFrameV1,
        event: ext_image_copy_capture_frame_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_image_copy_capture_frame_v1::Event;
        match event {
            Event::Ready => desk.copied = Some(Ok(())),
            Event::Failed { reason } => {
                desk.copied = Some(Err(Trouble::Copy(format!("{reason:?}"))));
            }
            _ => {}
        }
    }
}
