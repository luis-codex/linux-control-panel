use crate::domain::launcher::Hit;

/// El resultado que se eligió.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub hit: Hit,
}
