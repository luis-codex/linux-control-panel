use crate::domain::launcher::Hit;

/// Los resultados, del mejor al peor. Si hay alguno, el último es buscar el texto en la web.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub hits: Vec<Hit>,
}
