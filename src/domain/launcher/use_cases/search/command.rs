/// Lo que se ha escrito en el buscador.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub query: String,
    /// Cuántas filas caben, contando la de buscar en la web y la del resultado de una cuenta.
    pub limit: usize,
}
