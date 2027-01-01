//! Las imágenes de las ventanas que enseña la vista de los espacios: cuándo se piden y qué se
//! guarda de ellas.

use gpui::{AppContext as _, Context, Task};
use image::RgbaImage;

use super::state::{self, News, Signal};
use super::{Panel, Shell};
use crate::domain::previews::{self, Album};
use crate::domain::shared::service::ServiceError;

/// Lo que el escritorio lleva de las imágenes de las ventanas.
#[derive(Default)]
pub(super) struct Pictures {
    /// La última de cada ventana.
    pub album: Album,
    /// La tanda que las está rehaciendo, y si con ella en marcha se pidió otra.
    task: Option<Task<()>>,
    again: bool,
    /// Con la tanda en marcha se supo algo más nuevo de los espacios que lo que ella leyó al
    /// empezar: otro espacio en pantalla, una ventana menos.
    overtaken: bool,
    /// Se pidieron al apuntar a los espacios de la barra: al abrirse su vista, un momento
    /// después, no hace falta pedirlas otra vez.
    pub fresh: bool,
    /// A cuántos px físicos por px lógico de pantalla pinta la vista las ventanas. Lo dice la
    /// barra, que es quien sabe en qué pantalla está; sin saberlo se piden a lo mínimo.
    painted: f32,
    /// El último fallo que se contó.
    trouble: Option<String>,
}

impl Pictures {
    /// Se acaba de saber cómo están los espacios: lo que leyó la tanda en marcha es de antes.
    pub fn overtake(&mut self) {
        self.overtaken = true;
    }
}

impl Shell {
    /// La última imagen que se tiene de cada ventana.
    pub fn previews(&self) -> &Album {
        &self.pictures.album
    }

    /// A cuántos px físicos por px lógico de pantalla se sabe que la vista pinta las ventanas.
    pub fn windows_painted_at(&self) -> f32 {
        self.pictures.painted
    }

    /// La vista de los espacios pinta las ventanas a `painted` px físicos por px lógico de
    /// pantalla: sus imágenes se piden de ese tamaño, para no tener que agrandarlas. Si la
    /// vista está abierta se piden otra vez, que las que hay son de otra pantalla.
    pub fn paint_windows_at(&mut self, painted: f32, cx: &mut Context<Self>) {
        let before = previews::density(self.pictures.painted);
        self.pictures.painted = painted;
        if previews::density(painted) != before && self.is_open(Panel::Workspaces) {
            self.refresh_previews(cx);
        }
    }

    /// Vuelve a mirar los espacios y pide la imagen de cada ventana, sin bloquear. Mientras
    /// llegan se enseñan las que hubiera.
    pub(super) fn refresh_previews(&mut self, cx: &mut Context<Self>) {
        if self.pictures.task.is_some() {
            // De una tanda en una: al acabar esta se pide otra, con lo que haya entonces.
            self.pictures.again = true;
            return;
        }
        self.pictures.overtaken = false;
        let services = self.services.clone();
        let density = previews::density(self.pictures.painted);
        self.pictures.task = Some(cx.spawn(async move |this, cx| {
            let (news, shots) = cx
                .background_spawn(async move {
                    // Las ventanas que se retratan son las que hay ahora, no las de la última vez.
                    let news = state::read(&services, Signal::Workspaces);
                    let shots = match &news {
                        Ok(News::Workspaces(spaces)) => services
                            .previews
                            .capture(&previews::wanted(spaces, density)),
                        _ => Ok(Vec::new()),
                    };
                    (news, shots)
                })
                .await;
            // Si el escritorio ya se cerró no queda nada que poner al día.
            this.update(cx, |shell, cx| shell.previewed(news, shots, cx))
                .ok();
        }));
    }

    fn previewed(
        &mut self,
        news: Result<News, ServiceError>,
        shots: Result<Vec<(String, RgbaImage)>, ServiceError>,
        cx: &mut Context<Self>,
    ) {
        // La tanda es esta misma tarea, que ya acaba: se suelta sin cortarla.
        if let Some(task) = self.pictures.task.take() {
            task.detach();
        }
        // La tanda leyó los espacios al empezar, y retratar las ventanas lleva un rato. Si entre
        // tanto se supo algo más nuevo (se eligió otro espacio, se cerró una ventana), lo suyo ya
        // no vale: aplicarlo sería devolver la barra a como estaba el escritorio antes.
        let overtaken = std::mem::take(&mut self.pictures.overtaken);
        if !overtaken {
            self.learn(Signal::Workspaces, news, cx);
        }
        match shots {
            Ok(shots) => {
                self.pictures.trouble = None;
                let mut changed = self.pictures.album.keep(shots);
                if overtaken {
                    // Las imágenes sí valen, menos las de las ventanas que ya no están.
                    changed |= self.pictures.album.retain(&self.state.workspaces);
                }
                if changed {
                    cx.notify();
                }
            }
            Err(error) => {
                // Sin imágenes la vista enseña una placa por ventana. Se cuenta una vez, no
                // cada vez que se abre.
                let said = error.to_string();
                if self.pictures.trouble.as_deref() != Some(&said) {
                    eprintln!("linux-control-panel: sin imágenes de las ventanas: {said}");
                    self.pictures.trouble = Some(said);
                }
            }
        }
        if std::mem::take(&mut self.pictures.again) {
            self.refresh_previews(cx);
        }
    }

    /// Las imágenes, ya: para la demostración, cuyos servicios están en memoria y contestan al
    /// momento.
    pub(super) fn preview_now(&mut self) {
        let density = previews::density(self.pictures.painted);
        let wanted = previews::wanted(&self.state.workspaces, density);
        if let Ok(shots) = self.services.previews.capture(&wanted) {
            self.pictures.album.keep(shots);
        }
    }
}
