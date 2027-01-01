//! Los espacios de trabajo (workspaces): cuáles hay, en cuál se está y qué ventanas tiene cada
//! uno.

use super::layout::Rect;
use super::shared::service::{Changed, ServiceError, Watch};

#[cfg(test)]
mod tests;

/// Una ventana y el sitio que ocupa en la pantalla, en px lógicos: con eso se dibuja en la
/// miniatura de su espacio.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowBox {
    /// El nombre con el que el escritorio la conoce: con él se le pide su imagen. Vacío si no
    /// le da ninguno.
    pub id: String,
    pub class: String,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    /// Su número, desde 1.
    pub id: u32,
    pub windows: Vec<WindowBox>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Workspaces {
    list: Vec<Workspace>,
    active: Option<u32>,
}

impl Workspaces {
    /// `active`: el que está en pantalla; `None` si es uno sin número (los especiales).
    pub fn new(mut list: Vec<Workspace>, active: Option<u32>) -> Self {
        list.sort_by_key(|space| space.id);
        list.dedup_by_key(|space| space.id);
        Self { list, active }
    }

    /// De menor a mayor número.
    pub fn list(&self) -> &[Workspace] {
        &self.list
    }

    pub fn active(&self) -> Option<u32> {
        self.active
    }

    pub fn is_active(&self, id: u32) -> bool {
        self.active == Some(id)
    }

    /// Como si ya se hubiera cambiado a `id`: es lo que se enseña mientras el escritorio lo hace.
    pub fn switched_to(mut self, id: u32) -> Self {
        self.active = Some(id);
        if !self.list.iter().any(|space| space.id == id) {
            self.list.push(Workspace {
                id,
                windows: Vec::new(),
            });
            self.list.sort_by_key(|space| space.id);
        }
        self
    }
}

pub trait WorkspacesPort: Send + Sync {
    fn read(&self) -> Result<Workspaces, ServiceError>;
    /// Pone en pantalla el espacio `id`.
    fn switch(&self, id: u32) -> Result<(), ServiceError>;
    /// Avisa cuando cambia de espacio o cambian sus ventanas.
    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError>;
}
