//! Los avisos del centro, juntos por quién los manda, como en macOS: de un grupo se ve el aviso
//! más nuevo, con los demás asomando por debajo, hasta que alguien lo despliega.

use super::stack::Listed;
use super::{Center, Closure, Notice};

#[cfg(test)]
mod tests;

/// Los avisos de una misma aplicación, del más nuevo al más viejo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group<'a> {
    pub app: &'a str,
    pub notices: Vec<&'a Notice>,
}

/// Un renglón del centro de notificaciones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// La cabecera de un grupo desplegado: de quién son los avisos que siguen.
    Head(String),
    /// Un aviso suelto, o uno de un grupo desplegado.
    Card(Notice),
    /// El aviso más nuevo de un grupo plegado, y cuántos más tiene detrás.
    Top(Notice, usize),
    /// Lo que asoma de esos por debajo de él: de quién son y cuántos.
    Pile(String, usize),
}

impl Listed for Row {
    /// Un aviso es el mismo plegado que desplegado: al desplegar su grupo no vuelve a entrar.
    fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Head(one), Self::Head(other)) | (Self::Pile(one, _), Self::Pile(other, _)) => {
                one == other
            }
            (Self::Card(one) | Self::Top(one, _), Self::Card(other) | Self::Top(other, _)) => {
                one.id == other.id
            }
            _ => false,
        }
    }
}

impl Center {
    /// Los avisos guardados, por quién los manda: primero el grupo del aviso más nuevo y, en
    /// cada uno, del más nuevo al más viejo. Quien no dice quién es no se junta con nadie.
    pub fn groups(&self) -> Vec<Group<'_>> {
        let mut groups: Vec<Group<'_>> = Vec::new();
        for notice in &self.notices {
            let app = notice.message.app.as_str();
            let known = groups
                .iter_mut()
                .find(|group| !app.is_empty() && group.app == app);
            match known {
                Some(group) => group.notices.push(notice),
                None => groups.push(Group {
                    app,
                    notices: vec![notice],
                }),
            }
        }
        groups
    }

    /// Los renglones del centro, de arriba abajo. `unfolded` dice si el grupo de una aplicación
    /// está desplegado; el de un solo aviso es ese aviso, sin más.
    pub fn rows(&self, unfolded: impl Fn(&str) -> bool) -> Vec<Row> {
        let mut rows = Vec::new();
        for group in self.groups() {
            match group.notices.as_slice() {
                [] => {}
                [only] => rows.push(Row::Card((*only).clone())),
                [newest, behind @ ..] if !unfolded(group.app) => {
                    rows.push(Row::Top((*newest).clone(), behind.len()));
                    rows.push(Row::Pile(group.app.to_string(), behind.len()));
                }
                all => {
                    rows.push(Row::Head(group.app.to_string()));
                    rows.extend(all.iter().map(|notice| Row::Card((*notice).clone())));
                }
            }
        }
        rows
    }

    /// Cuántos avisos guarda de `app`.
    pub fn count_of(&self, app: &str) -> usize {
        self.notices
            .iter()
            .filter(|notice| notice.message.app == app)
            .count()
    }

    /// El usuario quita de en medio todos los avisos de `app`.
    pub fn dismiss_app(&mut self, app: &str) -> Vec<Closure> {
        // Los que no dicen de quién son no forman grupo: se quitan de uno en uno.
        if app.is_empty() {
            return Vec::new();
        }
        let theirs: Vec<u32> = self
            .notices
            .iter()
            .filter(|notice| notice.message.app == app)
            .map(|notice| notice.id)
            .collect();
        theirs
            .into_iter()
            .filter_map(|id| self.dismiss(id))
            .collect()
    }
}
