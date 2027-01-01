//! Qué cuelga de la barra y cuándo se abre y se cierra: al pulsar su elemento o con solo dejar
//! el puntero encima. Aquí no hay relojes ni GPUI: quien lo usa pone las esperas en marcha.

use std::time::Duration;

#[cfg(test)]
mod tests;

/// Las piezas que se abren desde la barra.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    ControlCenter,
    Spotlight,
    /// El menú que cuelga del logotipo del sistema.
    SystemMenu,
    /// Los espacios de trabajo en miniatura: cuelga de su indicador, en el centro de la barra.
    Workspaces,
    /// El centro de notificaciones: cuelga del reloj.
    Notifications,
    /// El monitor del equipo: cuelga de sus cifras en la barra.
    Monitor,
}

impl Panel {
    /// Si se abre con solo dejar el puntero sobre su elemento. El buscador no: se queda con el
    /// teclado, y eso no puede pasar por rozar la barra.
    pub fn opens_on_hover(self) -> bool {
        self != Self::Spotlight
    }
}

/// Lo que tarda en abrirse un panel con el puntero quieto sobre su elemento: cruzar la barra
/// camino de otra cosa no abre nada.
pub const DWELL: Duration = Duration::from_millis(110);
/// Lo que aguanta abierto un panel cuando el puntero sale de él y de su elemento: da tiempo a
/// cruzar de la barra al panel.
pub const GRACE: Duration = Duration::from_millis(280);

/// Por qué sigue abierto un panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Lo abrió el puntero al posarse: se cierra cuando se va.
    Hover,
    /// Se pidió con un clic o con una orden: se cierra con otro clic o al pulsar fuera.
    Pinned,
}

/// Qué hacer con la espera en marcha después de un cambio. Solo hay una a la vez.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// Dejar la que haya.
    Keep,
    /// Quitar la que haya.
    Cancel,
    /// Esperar [`DWELL`] y avisar con [`Hang::elapsed`].
    Dwell,
    /// Esperar [`GRACE`] y avisar con [`Hang::elapsed`].
    Grace,
}

/// El elemento de la barra sobre el que está el puntero. Varios pueden abrir el mismo panel.
pub type Source = &'static str;

/// Lo que cuelga de la barra ahora y dónde anda el puntero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hang {
    open: Option<(Panel, Hold)>,
    aim: Option<(Source, Panel)>,
    /// El puntero está sobre el panel abierto.
    inside: bool,
    /// El panel que se acaba de cerrar pulsando su elemento: con el puntero aún encima no se
    /// vuelve a abrir solo.
    snoozed: Option<Panel>,
}

impl Hang {
    pub fn open(&self) -> Option<Panel> {
        self.open.map(|(panel, _)| panel)
    }

    pub fn hold(&self) -> Option<Hold> {
        self.open.map(|(_, hold)| hold)
    }

    fn aimed(&self) -> Option<Panel> {
        self.aim.map(|(_, panel)| panel)
    }

    fn shut(&mut self) {
        self.open = None;
        self.inside = false;
    }

    /// El puntero se posa en `source`, que abre `panel`.
    pub fn aim(&mut self, source: Source, panel: Panel) -> Wait {
        if !panel.opens_on_hover() {
            return Wait::Keep;
        }
        self.aim = Some((source, panel));
        if self.snoozed == Some(panel) {
            return Wait::Cancel;
        }
        self.snoozed = None;
        match self.open {
            Some((open, _)) if open == panel => Wait::Cancel,
            // El buscador tiene el teclado: no se pierde por rozar la barra.
            Some((open, _)) if !open.opens_on_hover() => Wait::Keep,
            // Con un panel abierto, pasar a otro elemento cambia de panel al momento, como al
            // recorrer los menús de una barra.
            Some((_, hold)) => {
                self.open = Some((panel, hold));
                self.inside = false;
                Wait::Cancel
            }
            None => Wait::Dwell,
        }
    }

    /// El puntero sale de `source`. Si ya estaba en otro elemento no cambia nada: al pasar de
    /// uno a otro, la entrada puede llegar antes que la salida.
    pub fn leave(&mut self, source: Source) -> Wait {
        if self.aim.is_none_or(|(aimed, _)| aimed != source) {
            return Wait::Keep;
        }
        self.aim = None;
        self.snoozed = None;
        self.drifting()
    }

    /// El puntero entra en el panel abierto o sale de él.
    pub fn inside(&mut self, inside: bool) -> Wait {
        if self.open.is_none() {
            return Wait::Keep;
        }
        self.inside = inside;
        if inside {
            Wait::Cancel
        } else {
            self.drifting()
        }
    }

    /// Tras irse el puntero de algún sitio: la gracia, si lo abierto solo lo sostenía él.
    fn drifting(&self) -> Wait {
        match self.open {
            Some((panel, Hold::Hover)) if !self.inside && self.aimed() != Some(panel) => {
                Wait::Grace
            }
            _ => Wait::Cancel,
        }
    }

    /// Se pulsa el elemento de la barra de `panel`: fija el que abrió el puntero, cierra el que
    /// ya estaba fijo y abre cualquier otro.
    pub fn press(&mut self, panel: Panel) -> Wait {
        match self.open {
            Some((open, Hold::Pinned)) if open == panel => {
                self.shut();
                self.snoozed = Some(panel);
            }
            _ => {
                self.open = Some((panel, Hold::Pinned));
                self.inside = false;
            }
        }
        Wait::Cancel
    }

    /// Lo pide una orden de fuera (un atajo de teclado, otra instancia): abre `panel`, o lo
    /// cierra si ya estaba abierto.
    pub fn toggle(&mut self, panel: Panel) -> Wait {
        match self.open {
            Some((open, _)) if open == panel => self.shut(),
            _ => {
                self.open = Some((panel, Hold::Pinned));
                self.inside = false;
            }
        }
        Wait::Cancel
    }

    pub fn close(&mut self) -> Wait {
        self.shut();
        Wait::Cancel
    }

    /// `panel` ya hizo lo que ofrecía: se cierra, o no llega a abrirse. Con el puntero aún en su
    /// elemento de la barra no se abre solo; si anda por otro sitio no hay nada que frenar, y la
    /// próxima vez que se pose en el elemento se abrirá como siempre.
    pub fn dismiss(&mut self, panel: Panel) -> Wait {
        if self.open() == Some(panel) {
            self.shut();
        }
        if self.aimed() == Some(panel) {
            self.snoozed = Some(panel);
        }
        Wait::Cancel
    }

    /// Se cumplió la espera `wait`. Dice si cambió lo que está abierto.
    pub fn elapsed(&mut self, wait: Wait) -> bool {
        match (wait, self.open, self.aim) {
            (Wait::Dwell, None, Some((_, panel))) if self.snoozed != Some(panel) => {
                self.open = Some((panel, Hold::Hover));
                true
            }
            (Wait::Grace, Some((panel, Hold::Hover)), _)
                if !self.inside && self.aimed() != Some(panel) =>
            {
                self.shut();
                true
            }
            _ => false,
        }
    }
}
