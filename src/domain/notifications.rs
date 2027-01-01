//! Las notificaciones: lo que avisan las aplicaciones, lo que de ello guarda el centro de
//! notificaciones y lo que asoma un momento bajo la barra. Aquí no hay D-Bus, relojes ni GPUI.

use std::path::PathBuf;
use std::time::Duration;

use crate::domain::clock::Moment;
use crate::domain::shared::service::{Changed, ServiceError, Watch};

mod groups;
mod stack;
#[cfg(test)]
mod tests;
mod text;

pub use groups::{Group, Row};
pub use stack::{Listed, Placed, Stack};
pub use text::plain;
use text::{brief, clipped};

/// Avisos que asoman a la vez bajo la barra, como mucho. Al llegar otro se recoge el más viejo.
pub const BANNERS: usize = 3;
/// Avisos que guarda el centro. Al pasar de ahí se cierran los más viejos.
pub const KEPT: usize = 40;
/// Lo que asoma un aviso que no dice cuánto quiere, y entre qué dos tiempos se le hace caso al
/// que lo dice.
const STAY: Duration = Duration::from_secs(5);
const SHORTEST_STAY: Duration = Duration::from_secs(2);
const LONGEST_STAY: Duration = Duration::from_secs(30);
/// Lo que sigue asomado un aviso después de que el puntero lo suelte.
pub const AFTER_HOVER: Duration = Duration::from_secs(2);
/// La acción que una aplicación espera al pulsar el aviso entero.
pub const DEFAULT_ACTION: &str = "default";
/// Botones que caben en un aviso.
pub const BUTTONS: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Urgency {
    Low,
    #[default]
    Normal,
    /// No se va solo y asoma aunque se haya pedido no molestar.
    Critical,
}

/// Cuánto pide asomar un aviso.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Timeout {
    /// Lo que decida el escritorio.
    #[default]
    Default,
    /// Hasta que alguien lo quite.
    Never,
    After(Duration),
}

/// Algo que el aviso deja hacer: `key` es lo que se le devuelve a la aplicación.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub key: String,
    pub label: String,
}

/// Lo que manda una aplicación.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub app: String,
    pub summary: String,
    pub body: String,
    /// El archivo de su icono, si se encontró.
    pub icon: Option<PathBuf>,
    pub urgency: Urgency,
    pub timeout: Timeout,
    /// Solo asoma: no se guarda en el centro.
    pub transient: bool,
    pub actions: Vec<Action>,
}

impl Message {
    /// Lo más largo que se guarda de quién avisa, del título y del cuerpo, en letras: de sobra
    /// para lo que cabe en un aviso.
    pub const LONGEST: (usize, usize, usize) = (64, 256, 2048);

    /// El mismo mensaje con el texto listo para enseñarlo: sin marcas, en un párrafo y sin pasar
    /// de [`Self::LONGEST`]. Se hace una sola vez, al recibirlo: hacerlo dos veces se llevaría
    /// lo que su aplicación escribió con entidades para que se viera tal cual (`&lt;esto&gt;`).
    pub fn tidied(self) -> Self {
        Self {
            app: clipped(self.app.trim(), Self::LONGEST.0),
            summary: brief(&self.summary, Self::LONGEST.1),
            body: brief(&self.body, Self::LONGEST.2),
            ..self
        }
    }
}

/// Un aviso ya recibido: el número con el que la aplicación lo conoce y cuándo llegó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: u32,
    pub arrived: Moment,
    pub message: Message,
}

impl Notice {
    /// Lo que asoma bajo la barra. `None`: hasta que alguien lo quite.
    pub fn stay(&self) -> Option<Duration> {
        if self.message.urgency == Urgency::Critical {
            return None;
        }
        match self.message.timeout {
            Timeout::Never => None,
            Timeout::Default => Some(STAY),
            Timeout::After(wanted) => Some(wanted.clamp(SHORTEST_STAY, LONGEST_STAY)),
        }
    }

    /// Si pulsar el aviso entero le dice algo a la aplicación.
    pub fn has_default_action(&self) -> bool {
        self.message
            .actions
            .iter()
            .any(|action| action.key == DEFAULT_ACTION)
    }

    /// Las acciones que van en botones: todas menos la de pulsar el aviso entero.
    pub fn buttons(&self) -> impl Iterator<Item = &Action> {
        self.message
            .actions
            .iter()
            .filter(|action| action.key != DEFAULT_ACTION)
            .take(BUTTONS)
    }

    /// Hace cuánto llegó, como se dice: «ahora», «hace 5 min», «hace 2 h», «hace 3 d».
    pub fn age(&self, now: &Moment) -> String {
        match now.minutes_since(&self.arrived) {
            minutes if minutes < 1 => "ahora".to_string(),
            minutes if minutes < 60 => format!("hace {minutes} min"),
            minutes if minutes < 24 * 60 => format!("hace {} h", minutes / 60),
            minutes => format!("hace {} d", minutes / (24 * 60)),
        }
    }
}

/// Por qué se cerró un aviso, como se le cuenta a la aplicación que lo mandó.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Se le acabó el tiempo sin que nadie lo mirase.
    Expired,
    /// El usuario lo quitó.
    Dismissed,
    /// Lo retiró la propia aplicación.
    Withdrawn,
    /// Hubo que hacer sitio.
    Undefined,
}

impl Reason {
    /// El número que le da la especificación de notificaciones de escritorio.
    pub const fn code(self) -> u32 {
        match self {
            Self::Expired => 1,
            Self::Dismissed => 2,
            Self::Withdrawn => 3,
            Self::Undefined => 4,
        }
    }
}

/// Un aviso que se cerró y por qué: hay que contárselo a su aplicación.
pub type Closure = (u32, Reason);

/// Lo que pasó al llegar un aviso.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Posted {
    /// Asoma bajo la barra.
    pub shown: bool,
    /// Los avisos que se cerraron para hacerle sitio, o él mismo si no llegó a verse.
    pub closed: Vec<Closure>,
}

/// El centro de notificaciones: los avisos guardados y los que asoman ahora.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Center {
    /// Del más nuevo al más viejo.
    notices: Vec<Notice>,
    /// Los que asoman bajo la barra, del más nuevo al más viejo.
    banners: Vec<Notice>,
    /// Se pidió no molestar: los avisos se guardan sin asomar.
    quiet: bool,
}

impl Center {
    /// Un centro con esos avisos ya guardados, del más nuevo al más viejo, y nada asomando.
    pub fn holding(notices: Vec<Notice>) -> Self {
        Self {
            notices,
            ..Self::default()
        }
    }

    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    pub fn banners(&self) -> &[Notice] {
        &self.banners
    }

    pub fn is_quiet(&self) -> bool {
        self.quiet
    }

    pub fn set_quiet(&mut self, quiet: bool) {
        self.quiet = quiet;
    }

    /// El aviso `id`, esté guardado o solo asomando.
    pub fn find(&self, id: u32) -> Option<&Notice> {
        self.notices
            .iter()
            .chain(&self.banners)
            .find(|notice| notice.id == id)
    }

    /// Llega un aviso, o una versión nueva de uno que ya estaba. `watching`: el centro está
    /// abierto, así que se le ve llegar ahí y no asoma.
    pub fn post(&mut self, notice: Notice, watching: bool) -> Posted {
        let id = notice.id;
        let critical = notice.message.urgency == Urgency::Critical;
        let transient = notice.message.transient;
        let shown = !watching && (!self.quiet || critical);
        let mut closed = Vec::new();
        // Lo último que pasó va arriba, también si es una versión nueva de algo que ya estaba.
        self.notices.retain(|known| known.id != id);
        if !transient {
            self.notices.insert(0, notice.clone());
            while self.notices.len() > KEPT {
                if let Some(oldest) = self.notices.pop() {
                    self.banners.retain(|banner| banner.id != oldest.id);
                    closed.push((oldest.id, Reason::Undefined));
                }
            }
        }
        let showing = self.banners.iter().position(|banner| banner.id == id);
        match (shown, showing) {
            (true, Some(index)) => self.banners[index] = notice,
            (true, None) => {
                self.banners.insert(0, notice);
                while self.banners.len() > BANNERS {
                    if let Some(oldest) = self.banners.pop() {
                        closed.extend(self.unseen(oldest.id));
                    }
                }
            }
            (false, Some(index)) => {
                self.banners.remove(index);
            }
            (false, None) => {}
        }
        if !shown {
            closed.extend(self.unseen(id));
        }
        Posted { shown, closed }
    }

    /// Lo que hay que contar de un aviso que ha dejado de asomar: nada si sigue guardado; si
    /// era de los que no se guardan, que se acabó.
    fn unseen(&self, id: u32) -> Option<Closure> {
        let kept = self.notices.iter().any(|notice| notice.id == id);
        (!kept).then_some((id, Reason::Expired))
    }

    /// Se acabó el tiempo de asomar de `id`: se recoge, y sigue en el centro si se guardaba.
    pub fn expire(&mut self, id: u32) -> Option<Closure> {
        let before = self.banners.len();
        self.banners.retain(|banner| banner.id != id);
        (self.banners.len() != before)
            .then(|| self.unseen(id))
            .flatten()
    }

    /// Deja de asomar todo: se abre el centro, o en pantalla hay otro espacio de trabajo.
    pub fn retreat(&mut self) -> Vec<Closure> {
        let banners = std::mem::take(&mut self.banners);
        banners
            .iter()
            .filter_map(|banner| self.unseen(banner.id))
            .collect()
    }

    /// Quita `id` de todas partes. Dice si estaba.
    fn remove(&mut self, id: u32) -> bool {
        let before = self.notices.len() + self.banners.len();
        self.notices.retain(|notice| notice.id != id);
        self.banners.retain(|banner| banner.id != id);
        self.notices.len() + self.banners.len() != before
    }

    /// La aplicación retira su aviso. Dice si estaba.
    pub fn withdraw(&mut self, id: u32) -> bool {
        self.remove(id)
    }

    /// El usuario quita el aviso de en medio, o ya hizo con él lo que ofrecía.
    pub fn dismiss(&mut self, id: u32) -> Option<Closure> {
        self.remove(id).then_some((id, Reason::Dismissed))
    }

    /// El usuario vacía el centro.
    pub fn clear(&mut self) -> Vec<Closure> {
        let mut closed: Vec<Closure> = self.retreat();
        closed.extend(
            std::mem::take(&mut self.notices)
                .iter()
                .map(|notice| (notice.id, Reason::Dismissed)),
        );
        closed
    }
}

/// Algo que llega del servicio de notificaciones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Un aviso nuevo, o una versión nueva del aviso `id`. Su texto llega ya listo para
    /// enseñarlo ([`Message::tidied`]): quien lo recibe no lo vuelve a limpiar.
    Posted { id: u32, message: Message },
    /// La aplicación retira su aviso.
    Withdrawn(u32),
}

/// El servicio de notificaciones del escritorio: recibe los avisos de las aplicaciones y les
/// cuenta qué fue de ellos.
pub trait NotificationsPort: Send + Sync {
    /// Empieza a atender a las aplicaciones y avisa cada vez que llega algo. Falla si ya las
    /// atiende otro programa.
    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError>;

    /// Lo que llegó desde la última vez, por orden.
    fn take(&self) -> Vec<Event>;

    /// Cuenta a su aplicación que el aviso `id` se cerró.
    fn closed(&self, id: u32, reason: Reason) -> Result<(), ServiceError>;

    /// Cuenta a su aplicación que el usuario eligió `action` en el aviso `id`.
    fn invoked(&self, id: u32, action: &str) -> Result<(), ServiceError>;
}
