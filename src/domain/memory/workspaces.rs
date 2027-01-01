//! Los espacios de trabajo en memoria.

use std::sync::Mutex;

use super::{Watchers, locked};
use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::domain::workspaces::{Workspaces, WorkspacesPort};

pub struct MemoryWorkspaces {
    spaces: Mutex<Workspaces>,
    watchers: Watchers,
}

impl MemoryWorkspaces {
    pub fn new(spaces: Workspaces) -> Self {
        Self {
            spaces: Mutex::new(spaces),
            watchers: Watchers::default(),
        }
    }

    /// Como si el escritorio hubiera cambiado por su cuenta.
    pub fn put(&self, spaces: Workspaces) {
        *locked(&self.spaces) = spaces;
        self.watchers.tell();
    }
}

impl WorkspacesPort for MemoryWorkspaces {
    fn read(&self) -> Result<Workspaces, ServiceError> {
        Ok(locked(&self.spaces).clone())
    }

    fn switch(&self, id: u32) -> Result<(), ServiceError> {
        let mut spaces = locked(&self.spaces);
        *spaces = spaces.clone().switched_to(id);
        drop(spaces);
        self.watchers.tell();
        Ok(())
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        Ok(self.watchers.add(changed))
    }
}
