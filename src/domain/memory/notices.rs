//! En memoria, el servicio de notificaciones: los avisos se le dan a mano, como si los mandase
//! una aplicación, y apunta lo que se le contesta.

use std::sync::Mutex;

use super::{Watchers, locked};
use crate::domain::notifications::{Closure, Event, Message, NotificationsPort, Reason};
use crate::domain::shared::service::{Changed, ServiceError, Watch};

/// Algo que se le contó a una aplicación de su aviso.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Invoked(u32, String),
    Closed(u32, Reason),
}

#[derive(Default)]
pub struct MemoryNotifications {
    inbox: Mutex<Vec<Event>>,
    /// El último número que se dio a un aviso.
    last: Mutex<u32>,
    watchers: Watchers,
    /// Lo que se contó a las aplicaciones, por orden.
    replies: Mutex<Vec<Reply>>,
}

impl MemoryNotifications {
    /// Con esos avisos ya esperando, del más viejo al más nuevo.
    pub fn new(waiting: Vec<Message>) -> Self {
        let feed = Self::default();
        for message in waiting {
            feed.post(message);
        }
        feed
    }

    /// Una aplicación manda un aviso. Devuelve el número que le toca.
    pub fn post(&self, message: Message) -> u32 {
        let id = {
            let mut last = locked(&self.last);
            *last += 1;
            *last
        };
        self.replace(id, message);
        id
    }

    /// Una aplicación manda una versión nueva del aviso `id`.
    pub fn replace(&self, id: u32, message: Message) {
        locked(&self.inbox).push(Event::Posted { id, message });
        self.watchers.tell();
    }

    /// Una aplicación retira su aviso.
    pub fn withdraw(&self, id: u32) {
        locked(&self.inbox).push(Event::Withdrawn(id));
        self.watchers.tell();
    }

    /// Todo lo que se contó a las aplicaciones, por orden.
    pub fn replies(&self) -> Vec<Reply> {
        locked(&self.replies).clone()
    }

    /// Lo que se contó a las aplicaciones de avisos cerrados, por orden.
    pub fn closures(&self) -> Vec<Closure> {
        let closed = |reply: &Reply| match reply {
            Reply::Closed(id, reason) => Some((*id, *reason)),
            Reply::Invoked(..) => None,
        };
        locked(&self.replies).iter().filter_map(closed).collect()
    }

    /// Las acciones que se contó a las aplicaciones que el usuario eligió, por orden.
    pub fn invocations(&self) -> Vec<(u32, String)> {
        let invoked = |reply: &Reply| match reply {
            Reply::Invoked(id, action) => Some((*id, action.clone())),
            Reply::Closed(..) => None,
        };
        locked(&self.replies).iter().filter_map(invoked).collect()
    }
}

impl NotificationsPort for MemoryNotifications {
    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        Ok(self.watchers.add(changed))
    }

    fn take(&self) -> Vec<Event> {
        std::mem::take(&mut *locked(&self.inbox))
    }

    fn closed(&self, id: u32, reason: Reason) -> Result<(), ServiceError> {
        locked(&self.replies).push(Reply::Closed(id, reason));
        Ok(())
    }

    fn invoked(&self, id: u32, action: &str) -> Result<(), ServiceError> {
        locked(&self.replies).push(Reply::Invoked(id, action.to_string()));
        Ok(())
    }
}
