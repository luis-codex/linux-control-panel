//! Lo que las pruebas miran de la superficie de los paneles.

use super::{HANGING, HangingView};
use crate::ui::shell::Panel;

impl HangingView {
    /// Cuánto está presente cada panel.
    pub fn presence_of(&self, panel: Panel) -> f32 {
        HANGING
            .iter()
            .zip(&self.presence)
            .find(|(hanging, _)| **hanging == panel)
            .map_or(0.0, |(_, presence)| presence.get())
    }

    /// Cuánto hay de detalle en el panel de control.
    pub fn unfolded(&self) -> f32 {
        self.unfold.open()
    }

    /// Cuántos avisos asoman, contando los que aún se están yendo.
    pub fn banners_showing(&self) -> usize {
        self.banners.placed(true).len()
    }

    /// Cuánto está presente el volumen que asoma.
    pub fn hud_presence(&self) -> f32 {
        self.hud.get()
    }
}
