//! El servicio de notificaciones del escritorio (`org.freedesktop.Notifications`), por D-Bus: las
//! aplicaciones le mandan sus avisos y él les cuenta qué fue de ellos. Solo puede haber uno por
//! sesión: si ya lo atiende otro programa, este no arranca.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zbus::connection::Builder;
use zbus::fdo::RequestNameFlags;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::OwnedValue;
use zbus::{Connection, interface};

use crate::domain::notifications::{Event, NotificationsPort, Reason};
use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::infra::shared::icons;

mod letter;
#[cfg(test)]
mod tests;

use letter::Letter;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// Lo que este servicio sabe hacer, con los nombres de la especificación: botones, cuerpo,
/// iconos quietos y guardar los avisos hasta que alguien los quite.
const CAPABILITIES: [&str; 4] = ["actions", "body", "icon-static", "persistence"];
/// La versión de la especificación que sigue.
const SPEC: &str = "1.2";

/// Un candado envenenado solo dice que otro hilo falló con él cogido: el dato sigue ahí.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(error: &zbus::Error) -> ServiceError {
    ServiceError::Failed {
        command: NAME.to_string(),
        detail: match error {
            zbus::Error::NameTaken => "ya atiende las notificaciones otro programa".to_string(),
            other => other.to_string(),
        },
    }
}

/// Algo que llegó por el bus y aún no se ha recogido.
enum Arrival {
    Posted { id: u32, letter: Letter },
    Withdrawn(u32),
}

/// Lo que comparten el servicio y quien atiende el bus.
#[derive(Default)]
struct Shared {
    inbox: Mutex<Vec<Arrival>>,
    numbers: Mutex<Numbers>,
    changed: Mutex<Option<Changed>>,
}

impl Shared {
    fn deliver(&self, arrival: Arrival) {
        locked(&self.inbox).push(arrival);
        let changed = locked(&self.changed).clone();
        if let Some(changed) = changed {
            changed();
        }
    }
}

/// Los números de los avisos. Uno nuevo estrena número; el que sustituye a otro, o lleva la
/// misma etiqueta que otro de su aplicación, se queda con el de ese.
#[derive(Default)]
struct Numbers {
    last: u32,
    tagged: HashMap<(String, String), u32>,
    /// Los de los avisos que siguen a la vista o en el centro: no se le dan a otro.
    alive: HashSet<u32>,
}

impl Numbers {
    fn give(&mut self, replaces: u32, app: &str, tag: Option<&str>) -> u32 {
        let key = tag.map(|tag| (app.to_string(), tag.to_string()));
        let known = key.as_ref().and_then(|key| self.tagged.get(key).copied());
        let id = match (replaces, known) {
            (0, Some(known)) => known,
            (0, None) => self.fresh(),
            (replaces, _) => {
                // Puede venir de antes de arrancar: que no se le dé luego a otro.
                self.last = self.last.max(replaces);
                replaces
            }
        };
        if let Some(key) = key {
            self.tagged.insert(key, id);
        }
        self.alive.insert(id);
        id
    }

    /// El siguiente número sin dueño. Tras el último posible se vuelve a empezar, y ahí pueden
    /// seguir vivos avisos de hace mucho, o haber llegado uno que decía sustituir a un número
    /// altísimo: esos se saltan. El cero tampoco se da: significa «ninguno».
    fn fresh(&mut self) -> u32 {
        loop {
            self.last = self.last.checked_add(1).unwrap_or(1);
            if !self.alive.contains(&self.last) {
                return self.last;
            }
        }
    }

    /// El aviso `id` ya no está en ningún sitio: su número queda libre y su etiqueta, sin él.
    fn forget(&mut self, id: u32) {
        self.alive.remove(&id);
        self.tagged.retain(|_, tagged| *tagged != id);
    }
}

/// Quien atiende a las aplicaciones en el bus.
struct Daemon {
    shared: Arc<Shared>,
}

#[interface(name = "org.freedesktop.Notifications")]
impl Daemon {
    async fn get_capabilities(&self) -> Vec<String> {
        CAPABILITIES.map(str::to_string).to_vec()
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let letter = Letter::read(
            app_name,
            app_icon,
            summary,
            body,
            actions,
            &hints,
            expire_timeout,
        );
        let id =
            locked(&self.shared.numbers).give(replaces_id, &letter.app_name, letter.tag.as_deref());
        self.shared.deliver(Arrival::Posted { id, letter });
        id
    }

    async fn close_notification(
        &self,
        id: u32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        locked(&self.shared.numbers).forget(id);
        self.shared.deliver(Arrival::Withdrawn(id));
        Self::notification_closed(&emitter, id, Reason::Withdrawn.code()).await?;
        Ok(())
    }

    async fn get_server_information(&self) -> (String, String, String, String) {
        let name = env!("CARGO_PKG_NAME").to_string();
        (
            name.clone(),
            name,
            env!("CARGO_PKG_VERSION").to_string(),
            SPEC.to_string(),
        )
    }

    #[zbus(signal)]
    async fn notification_closed(
        emitter: &SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(
        emitter: &SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
}

pub struct DbusNotifications {
    /// La dirección del bus. `None`: el de la sesión.
    address: Option<String>,
    /// Dónde buscar los iconos de los avisos.
    data_dirs: Vec<PathBuf>,
    theme: Option<String>,
    shared: Arc<Shared>,
    /// La conexión con el bus, mientras se atiende.
    connection: Arc<Mutex<Option<Connection>>>,
}

impl DbusNotifications {
    /// El servicio en el bus de la sesión o, si se da una dirección, en ese otro: para probarlo
    /// sin quitarle los avisos a nadie.
    pub fn new(address: Option<String>) -> Self {
        Self::with_icons(address, icons::data_dirs(), icons::system_theme())
    }

    /// El mismo servicio buscando los iconos en esas carpetas y en ese tema.
    pub fn with_icons(
        address: Option<String>,
        data_dirs: Vec<PathBuf>,
        theme: Option<String>,
    ) -> Self {
        Self {
            address,
            data_dirs,
            theme,
            shared: Arc::new(Shared::default()),
            connection: Arc::new(Mutex::new(None)),
        }
    }

    /// Manda una señal a las aplicaciones, si se las está atendiendo.
    fn emit(&self, signal: Signal<'_>) -> Result<(), ServiceError> {
        let Some(connection) = locked(&self.connection).clone() else {
            return Ok(());
        };
        zbus::block_on(async {
            let daemon = connection
                .object_server()
                .interface::<_, Daemon>(PATH)
                .await?;
            let emitter = daemon.signal_emitter();
            match signal {
                Signal::Closed(id, reason) => {
                    Daemon::notification_closed(emitter, id, reason.code()).await
                }
                Signal::Invoked(id, action) => Daemon::action_invoked(emitter, id, action).await,
            }
        })
        .map_err(|error| failed(&error))
    }
}

/// Lo que se les cuenta a las aplicaciones.
enum Signal<'a> {
    Closed(u32, Reason),
    Invoked(u32, &'a str),
}

impl NotificationsPort for DbusNotifications {
    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        *locked(&self.shared.changed) = Some(changed);
        let daemon = Daemon {
            shared: self.shared.clone(),
        };
        let address = self.address.clone();
        // zbus atiende el bus en un hilo suyo; aquí solo se espera a tener el nombre.
        let connection = zbus::block_on(async move {
            let builder = match &address {
                Some(address) => Builder::address(address.as_str())?,
                None => Builder::session()?,
            };
            let connection = builder.serve_at(PATH, daemon)?.build().await?;
            // Ni se le quita el nombre a quien ya lo tenga ni se hace cola por él: si hay otro
            // servicio de notificaciones, manda ese.
            connection
                .request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into())
                .await?;
            Ok::<_, zbus::Error>(connection)
        })
        .map_err(|error| failed(&error))?;
        *locked(&self.connection) = Some(connection);
        let slot = self.connection.clone();
        Ok(Watch::new(move || {
            // Al soltar la conexión se deja el nombre y acaba el hilo que la atendía.
            locked(&slot).take();
        }))
    }

    fn take(&self) -> Vec<Event> {
        let arrivals = std::mem::take(&mut *locked(&self.shared.inbox));
        arrivals
            .into_iter()
            .map(|arrival| match arrival {
                Arrival::Posted { id, letter } => Event::Posted {
                    id,
                    message: letter
                        .message(|name| icons::find(name, &self.data_dirs, self.theme.as_deref())),
                },
                Arrival::Withdrawn(id) => Event::Withdrawn(id),
            })
            .collect()
    }

    fn closed(&self, id: u32, reason: Reason) -> Result<(), ServiceError> {
        locked(&self.shared.numbers).forget(id);
        self.emit(Signal::Closed(id, reason))
    }

    fn invoked(&self, id: u32, action: &str) -> Result<(), ServiceError> {
        self.emit(Signal::Invoked(id, action))
    }
}
